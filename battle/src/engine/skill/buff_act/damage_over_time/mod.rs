use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{DamageFormulaInput, attribute_scaled_damage, calculate_genesis, handler as damage},
    entity::attr::AttrId,
    event::kind::EventKind,
    manager::{
        BattleManagers,
        buff::{BuffAmount, BuffCommand, BuffRemove, BuffRemoveSelector, BuffSetAmount},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self,
            registry::{self, BuffActKind},
        },
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

#[derive(Clone, Copy)]
enum DamageOverTimeKind {
    Burn,
    Dot,
    Poison,
    Radiance,
    /// 925 BuffAddActAndHurt (9-13 【清洗】): every holder action costs a share of the
    /// holder's own attribute per layer.
    ActionHurt,
}

impl DamageOverTimeKind {
    fn from_subscriber(subscriber: &BuffActSubscriber) -> Option<Self> {
        match registry::kind(subscriber.key.definition.opcode, &subscriber.act_type)? {
            BuffActKind::Burn => Some(Self::Burn),
            BuffActKind::Dot => Some(Self::Dot),
            BuffActKind::Poison => Some(Self::Poison),
            BuffActKind::Radiance => Some(Self::Radiance),
            BuffActKind::BuffAddActAndHurt => Some(Self::ActionHurt),
            _ => None,
        }
    }
}

pub fn supports_dot(args: &[i32]) -> bool {
    matches!(
        args,
        [0, attr_id, permille] if *attr_id == AttrId::Attack.id() && *permille > 0
    ) || matches!(
        args,
        [1, attr_id, permille]
            if matches!(
                AttrId::from_raw(*attr_id),
                Some(AttrId::CurrentHp | AttrId::Hp)
            ) && *permille > 0
    ) || matches!(
        args,
        [1, current_hp, rate, 0, max_hp, cap]
            if AttrId::from_raw(*current_hp) == Some(AttrId::CurrentHp)
                && AttrId::from_raw(*max_hp) == Some(AttrId::Hp)
                && *rate > 0
                && *cap > 0
    )
}

/// 【清洗】 `925#0#101#10`: 1% of the holder's max HP per layer after each of its actions
/// (official 9-13 rounds: 112 / 225 for one / two layers on an 11.25k-HP holder).
pub fn supports_action_hurt(args: &[i32]) -> bool {
    matches!(args, [0, attr_id, permille]
        if AttrId::from_raw(*attr_id) == Some(AttrId::Hp) && *permille > 0)
}

pub fn supports_round_end_dot(args: &[i32]) -> bool {
    supports_dot(args)
        || matches!(
            args,
            [0, attr_id, permille] if *attr_id == AttrId::Hp.id() && *permille > 0
        )
}

/// Arguments of every active act of `kind` held by `owner_uid`.
fn holder_acts(
    managers: &BattleManagers,
    owner_uid: i64,
    kind: BuffActKind,
) -> impl Iterator<Item = Vec<i32>> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(move |feature| feature.owner_uid == owner_uid && buff_act::is_kind(feature, kind))
        .map(|feature| feature.values.into_iter().skip(1).collect())
}

pub fn matches(subscriber: &BuffActSubscriber) -> bool {
    DamageOverTimeKind::from_subscriber(subscriber).is_some()
}

pub fn damage_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    tick_rule_ops(managers, pool, determinism, subscriber, None)
}

/// One tick: the act's marker, then its damage. `poison_stack` replaces the poison's summed
/// damage with one stack's.
fn tick_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    poison_stack: Option<i32>,
) -> Vec<RuleOp> {
    let Some(damage) =
        damage_rule_op_with(managers, pool, determinism, subscriber, false, poison_stack)
    else {
        return Vec::new();
    };
    let mut ops = Vec::new();
    if let Some(effect_type) =
        super::wire::find(subscriber.key.definition.opcode, &subscriber.act_type).and_then(|wire| {
            wire.markers(super::wire::WirePhase::Static)
                .first()
                .or_else(|| wire.markers(super::wire::WirePhase::Add).first())
        })
    {
        ops.push(RuleOp::BuffFeatureMarker(
            crate::engine::manager::buff::BuffMarkerResult::new(
                subscriber.owner_uid,
                *effect_type,
                subscriber.buff_id,
                subscriber.key.definition.opcode,
            ),
        ));
    }
    ops.push(damage);
    ops
}

/// Periodic burn, poison and 【清洗】 ticks are absorbed by shields like genesis damage: official
/// 0532 925 81 taken whole by 炼金容器's shield (reduceShieldBuffMap 1115#81, effectNum 0); 0540 R4
/// 圣火效果1 (726) 195 and 90151 (803) 410 on 维拉, both into shield 1220. Dot / Radiance ticks,
/// critical poison ticks and the detonate / repeat paths keep the plain loss until a capture shows
/// them.
fn shielded_tick(op: RuleOp) -> RuleOp {
    match op {
        RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
            origin,
            source_uid,
            target_uid,
            amount,
            config_effect,
            hurt: Some(hurt),
        }))) if !hurt.is_crit => RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
            crate::engine::manager::hp::HpDamage {
                origin,
                source_uid,
                target_uid,
                amount,
                config_effect,
                effect_kind: crate::engine::manager::hp::DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    display_amount: None,
                    ..hurt
                },
                leech: None,
            },
        ))),
        other => other,
    }
}

/// The periodic tick of a burn (726), poison (803) or 【清洗】 (925) holder: `damage_rule_ops`
/// with the hit turned into shield-absorbable genesis damage (see `shielded_tick`).
pub fn periodic_tick_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    poison_stack_ticks(managers, pool, determinism, subscriber)
        .unwrap_or_else(|| damage_rule_ops(managers, pool, determinism, subscriber))
        .into_iter()
        .map(shielded_tick)
        .collect()
}

/// A layered poison ticks once per layer at its stack's damage: official 1146 (10-21) 【蚀骨】
/// 110200101 (`803#50#0`, one buff whose layer grows) ticks 3, 4 ... 14 times a round, each time
/// with its own marker (213) and hit (130), as many as the holder's layers. Separate poison copies
/// (31100143, 21231) already tick once each; a single-stack poison is unchanged.
fn poison_stack_ticks(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Option<Vec<RuleOp>> {
    if !matches!(
        DamageOverTimeKind::from_subscriber(subscriber),
        Some(DamageOverTimeKind::Poison)
    ) {
        return None;
    }
    let stacks = managers.buff.dot_stack_damages(
        subscriber.owner_uid,
        subscriber.key.definition.opcode,
        subscriber.buff_uid,
    )?;
    (stacks.len() > 1).then(|| {
        stacks
            .into_iter()
            .flat_map(|damage| tick_rule_ops(managers, pool, determinism, subscriber, Some(damage)))
            .collect()
    })
}

/// 925 【清洗】: one tick per holder action. A hidden helper skill (no skill-table icon) is no
/// action: official 0532 R3/R4, 维拉's 30870171 heal cast from her passive 30870161 never ticks,
/// while 兔毛手袋's card 炼金容器 30470151 cast from its passive 30470171 does.
pub fn action_hurt_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: &crate::engine::event::payload::BattleEvent,
) -> Vec<RuleOp> {
    if let crate::engine::event::payload::BattleEvent::SkillAction(action) = event
        && managers.catalog().skill_icon(action.skill_id) == 0
    {
        return Vec::new();
    }
    periodic_tick_rule_ops(managers, pool, determinism, subscriber)
}

/// 202 round-end Dot: one tick per layer for a holder-max-HP Dot (深寒: official 1040/1134 tick
/// the per-layer amount once for every layer), one summed tick otherwise.
///
/// The holder-max-HP ticks go into shields (`shielded_tick`): official 1119 (10-13) R1 each
/// hero's 深寒 tick (214/185/338) left effectNum 0 under 炼金容器's shield, and in R2 维拉's 214
/// left 93 once only 121 shield was left; 1040 (10-22) shows the same. Other 202 Dots keep the
/// plain loss until a capture shows them.
pub fn round_end_dot_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    if matches!(subscriber.args.as_slice(), [1, attr, _] if *attr == AttrId::Hp.id()) {
        layered_damage_rule_ops(managers, pool, determinism, subscriber)
            .into_iter()
            .map(shielded_tick)
            .collect()
    } else {
        // Official 1312 (10-19) R5: 90221's 202 tick (`202#1#100#100#0#101#100`) left 0 under
        // 炼金容器's shield as well.
        damage_rule_ops(managers, pool, determinism, subscriber)
            .into_iter()
            .map(shielded_tick)
            .collect()
    }
}

/// 203 Dot ticks go into shields too: official 1312 (10-19) R5, 5051 (`203#0#102#1000`) and
/// 90231 left 0 on shielded heroes and 156 on 维拉 once her shield ran out.
pub fn shielded_dot_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    damage_rule_ops(managers, pool, determinism, subscriber)
        .into_iter()
        .map(shielded_tick)
        .collect()
}

pub fn layered_damage_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    let mut layer = subscriber.clone();
    layer.amount = 1;
    (0..subscriber.amount.max(1))
        .flat_map(|_| damage_rule_ops(managers, pool, determinism, &layer))
        .collect()
}

pub(crate) fn damage_rule_op(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    remaining_duration: bool,
) -> Option<RuleOp> {
    damage_rule_op_with(managers, pool, determinism, subscriber, remaining_duration, None)
}

fn damage_rule_op_with(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    remaining_duration: bool,
    poison_stack: Option<i32>,
) -> Option<RuleOp> {
    let kind = DamageOverTimeKind::from_subscriber(subscriber)?;
    if matches!(kind, DamageOverTimeKind::Burn)
        && holder_acts(managers, subscriber.owner_uid, BuffActKind::ImmunityBurn)
            .next()
            .is_some()
    {
        return None;
    }
    let origin = super::command_origin(subscriber)?;
    // A field-granted Dot that scales off its holder keeps the field (uid 0) as its source:
    // official 寒气弥漫 【深寒】 ticks report fromUid 0 and carry no holder genesis bonus.
    let owner_scaled_field_dot = subscriber.source_uid == 0
        && matches!(kind, DamageOverTimeKind::Dot)
        && matches!(subscriber.args.as_slice(), [1, _, _]);
    let source_uid = if subscriber.source_uid != 0 || owner_scaled_field_dot {
        subscriber.source_uid
    } else {
        subscriber.owner_uid
    };
    let mut amount = match (kind, subscriber.args.as_slice()) {
        (DamageOverTimeKind::Poison, _) if remaining_duration => {
            managers.buff.dot_remaining_damage_for_owner(
                subscriber.owner_uid,
                subscriber.key.definition.opcode,
                subscriber.buff_uid,
            )?
        }
        // The amount recorded at the grant; a Dot restored from the wire (a seeded or resumed
        // fight) has no record, so it reads its applier's attribute now (official 2205, 10-17:
        // 【流血】 5052 `203#0#102#1000` ticks 1290 on every 兔毛手袋 cast).
        (DamageOverTimeKind::Dot, [0, raw_attr, permille]) => managers
            .buff
            .dot_damage_for_owner(
                subscriber.owner_uid,
                subscriber.key.definition.opcode,
                subscriber.buff_uid,
            )
            .or_else(|| {
                Some(attribute_scaled_damage(
                    effective_attribute(managers, source_uid, AttrId::from_raw(*raw_attr)?),
                    *permille,
                    subscriber.amount.max(1),
                ))
            })?,
        (DamageOverTimeKind::Dot, [0, ..]) => managers.buff.dot_damage_for_owner(
            subscriber.owner_uid,
            subscriber.key.definition.opcode,
            subscriber.buff_uid,
        )?,
        (DamageOverTimeKind::Poison, _) if poison_stack.is_some() => poison_stack?,
        (DamageOverTimeKind::Poison, _) => managers.buff.dot_damage_for_owner(
            subscriber.owner_uid,
            subscriber.key.definition.opcode,
            subscriber.buff_uid,
        )?,
        (DamageOverTimeKind::Dot, [1, current_hp, rate, 0, max_hp, cap]) => {
            attribute_scaled_damage(
                effective_attribute(
                    managers,
                    subscriber.owner_uid,
                    AttrId::from_raw(*current_hp)?,
                ),
                *rate,
                subscriber.amount.max(1),
            )
            .min(attribute_scaled_damage(
                effective_attribute(managers, source_uid, AttrId::from_raw(*max_hp)?),
                *cap,
                subscriber.amount.max(1),
            ))
        }
        (
            DamageOverTimeKind::Burn
            | DamageOverTimeKind::Dot
            | DamageOverTimeKind::Radiance
            | DamageOverTimeKind::ActionHurt,
            [mode, attr_id, permille],
        ) => {
            let attr_id = AttrId::from_raw(*attr_id)?;
            let attribute_uid = match kind {
                DamageOverTimeKind::Burn | DamageOverTimeKind::ActionHurt => subscriber.owner_uid,
                DamageOverTimeKind::Dot if *mode == 1 => subscriber.owner_uid,
                DamageOverTimeKind::Dot => source_uid,
                DamageOverTimeKind::Poison | DamageOverTimeKind::Radiance => source_uid,
            };
            // 深寒 keeps the holder's max HP from its first grant (captures 1040, 1134).
            let snapshot = (matches!(kind, DamageOverTimeKind::Dot)
                && *mode == 1
                && attr_id == AttrId::Hp)
                .then(|| {
                    managers.buff.attr_snapshot(
                        subscriber.buff_uid,
                        subscriber.owner_uid,
                        attr_id,
                    )
                })
                .flatten();
            attribute_scaled_damage(
                snapshot.unwrap_or_else(|| effective_attribute(managers, attribute_uid, attr_id)),
                *permille,
                subscriber.amount.max(1),
            )
        }
        _ => return None,
    };
    let is_crit = matches!(kind, DamageOverTimeKind::Poison)
        && poison_can_crit(managers, pool, source_uid)
        && determinism.roll_hidden_crit(
            subscriber.buff_id,
            source_uid,
            subscriber.owner_uid,
            damage::crit_chance(source_uid, subscriber.owner_uid, pool, managers, &[]),
        );
    let crit_multiplier = if is_crit {
        damage::crit_damage_multiplier(source_uid, subscriber.owner_uid, pool, managers)
    } else {
        1000
    };
    let mut formula = DamageFormulaInput::genesis(
        amount,
        1_000,
        crate::engine::damage::modifiers::genesis_multiplier(
            managers,
            source_uid,
            subscriber.owner_uid,
            crate::engine::damage::modifiers::GenesisSource::Periodic,
        ),
    );
    if matches!(kind, DamageOverTimeKind::Poison) {
        formula.poison_multiplier = Some(poison_damage_multiplier(
            managers,
            source_uid,
            subscriber.owner_uid,
        ));
    }
    formula.crit_multiplier = crit_multiplier;
    formula.is_crit = is_crit;
    let trace = calculate_genesis(formula);
    amount = trace.amount;
    if matches!(kind, DamageOverTimeKind::Burn) {
        amount = super::burn_real_hurt_fix::adjusted_amount(managers, subscriber.owner_uid, amount);
    }
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "genesis buff_act={} buff={} buff_uid={} source={source_uid} target={} trace={trace:?}",
            subscriber.key.definition.opcode,
            subscriber.buff_id,
            subscriber.buff_uid,
            subscriber.owner_uid,
        );
    }
    (amount > 0).then_some(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
        HpLoss {
            origin,
            source_uid,
            target_uid: subscriber.owner_uid,
            amount,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: source_uid,
                is_crit,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: subscriber.key.definition.opcode,
                buff_uid: subscriber.buff_uid,
                hurt_effect_type: if is_crit {
                    EffectType::Origincrit as i32
                } else {
                    EffectType::Origindamage as i32
                },
                display_amount: Some(amount),
            }),
        },
    ))))
}

pub(super) fn poison_damage_multiplier(
    managers: &BattleManagers,
    source_uid: i64,
    target_uid: i64,
) -> i32 {
    let value = |uid, attr_id| {
        managers.attribute.get(uid, attr_id)
            + managers.buff.attribute_delta(uid, attr_id)
            + super::attr_from_entity::active_delta(managers, uid, attr_id)
    };
    (1_000 + value(source_uid, AttrId::PoisonDmgBonus)
        - value(target_uid, AttrId::PoisonDmgTakenReduction))
    .max(0)
}

pub(super) fn poison_can_crit(
    managers: &BattleManagers,
    pool: &TargetPool,
    source_uid: i64,
) -> bool {
    let Some(team) = pool.team_type(source_uid) else {
        return false;
    };
    managers
        .buff
        .active_features(&managers.hp)
        .iter()
        .any(|feature| {
            pool.team_type(feature.owner_uid) == Some(team)
                && buff_act::is_kind(feature, BuffActKind::PoisonSettleCanCrit)
        })
}

fn effective_attribute(managers: &BattleManagers, uid: i64, attr_id: AttrId) -> i32 {
    match attr_id {
        AttrId::Attack => {
            let base = managers.attribute.base(uid, attr_id);
            let rate = 1000
                + managers.attribute.get(uid, attr_id)
                + managers.buff.attribute_delta(uid, attr_id);
            base * rate.max(0) / 1000
        }
        AttrId::Hp => managers.hp.max(uid),
        AttrId::CurrentHp => managers.hp.current(uid),
        AttrId::LostHp => (managers.hp.max(uid) - managers.hp.current(uid)).max(0),
        _ => managers.attribute.get(uid, attr_id) + managers.buff.attribute_delta(uid, attr_id),
    }
}

pub fn settlement_rule_op(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
) -> Option<RuleOp> {
    let kind = DamageOverTimeKind::from_subscriber(subscriber)?;
    if matches!(kind, DamageOverTimeKind::Burn)
        && holder_acts(managers, subscriber.owner_uid, BuffActKind::LockBurn)
            .any(|args| args == [subscriber.buff_id])
    {
        return None;
    }
    let buff = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?;
    let current = buff.layer.unwrap_or_default();
    let next = settled_layer(kind, &subscriber.args, current)?;
    if next == 0 {
        Some(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::Deactivate(BuffRemove {
                origin: super::command_origin(subscriber)?,
                target_uid: subscriber.owner_uid,
                selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
            }),
        )))
    } else {
        Some(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::SetAmount(BuffSetAmount {
                origin: super::command_origin(subscriber)?,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                amount: BuffAmount::Layer(next),
            }),
        )))
    }
}

pub fn settlement_rule_ops(
    managers: &BattleManagers,
    owner_uids: &[i64],
) -> Vec<(BuffActSubscriber, RuleOp)> {
    crate::engine::skill::subscriber::active_buffs_for_owners(
        managers,
        EventKind::RoundEnd,
        owner_uids,
    )
    .into_iter()
    .filter(matches)
    .filter_map(|subscriber| settlement_rule_op(managers, &subscriber).map(|op| (subscriber, op)))
    .collect()
}

fn settled_layer(kind: DamageOverTimeKind, args: &[i32], current: i32) -> Option<i32> {
    match kind {
        DamageOverTimeKind::Burn | DamageOverTimeKind::Radiance => Some(current / 2),
        DamageOverTimeKind::Dot if matches!(args, [0, attr_id, _] if AttrId::from_raw(*attr_id) == Some(AttrId::Hp)) => {
            Some(current / 2)
        }
        DamageOverTimeKind::Dot => None,
        DamageOverTimeKind::Poison | DamageOverTimeKind::ActionHurt => None,
    }
}

// Burn's first argument is its Healing Taken reduction, which does not stack.
pub(crate) fn burn_healing_taken(
    feature: &crate::engine::manager::buff::ActiveBuffFeature,
    _missing_permille: i32,
) -> Option<i32> {
    feature.values.get(1).map(|value| value.saturating_neg())
}

#[cfg(test)]
mod tests;
