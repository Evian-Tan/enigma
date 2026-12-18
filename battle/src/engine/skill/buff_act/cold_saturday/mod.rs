//! 冷周六 (hero 3116): 蛇巢, 石棉鳞片 and the 嘶嘶！ cards they turn into.
//!
//! - 947 AddSelfSkill3Card `skill#count`: when it fires (effect time 306, round
//!   end) the owner is dealt `count` copies of their card `skill`.
//! - 950 ConsumeBuffAddSelfSkill3Card `buffType#cost#skill`: at the round's card
//!   setup (105), an owner holding `cost` layers of `buffType` spends them and is
//!   dealt `skill`.
//! - 948 ColdSaturdayHurt `base#perLayer#lose#nest`: at round end (302) the bearer
//!   takes (base + perLayer * layers)‰ of the source's attack as genesis damage,
//!   which can crit and counts Ultimate Might; it then loses `lose` layers and the
//!   source gains as many layers of `nest`.
//! - 949 ColdSaturdayPro `extra#skill`, put on the bearer by the ultimate, makes
//!   each layer deal `extra`‰ more that round and turns every layer into a `skill`
//!   card for the source instead.
//!
//! The captured official rounds of 2026-12-12 show this order: the damage step
//! carries a marker naming the buff, the genesis hit, then ColdSaturdayHurt
//! (target = bearer, num = layers spent, reserveStr = source uid) and any cards;
//! the nest gain comes before the scale loss.
//!
//! "若自身退场，剩余【石棉鳞片】将转移给攻击最高的友方": when the bearer dies, 948 also
//! answers its death. The capture of 2026-12-13 01:32 shows seven such hand-overs:
//! every scale it still carries goes, from the same 冷周六, to its living teammate
//! on the field with the highest attack (the front-most one on a tie), right after
//! the fatal blow and before any death reaction. A bearer under the ultimate's 949
//! has its scales recycled into 嘶嘶！ cards at once instead (ColdSaturdayHurt with
//! no damage, then the cards).

use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{DamageFormulaInput, calculate_genesis, handler as damage},
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffGrant, BuffSelector, DepletedBuff},
        card::{CardAddGenerated, CardCommand},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{self, registry::BuffActKind},
        rule::{
            DefinitionKey,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports_add_self_skill3_card(args: &[i32]) -> bool {
    matches!(args, [skill, count] if *skill > 0 && *count > 0)
}

pub fn supports_consume_buff_add_self_skill3_card(args: &[i32]) -> bool {
    matches!(args, [buff_type, cost, skill] if *buff_type > 0 && *cost > 0 && *skill > 0)
}

pub fn supports_cold_saturday_hurt(args: &[i32]) -> bool {
    matches!(args, [base, per_layer, lose, nest]
        if *base >= 0 && *per_layer >= 0 && *lose > 0 && *nest > 0)
}

pub fn supports_cold_saturday_pro(args: &[i32]) -> bool {
    matches!(args, [extra, skill] if *extra >= 0 && *skill > 0)
}

fn fires_on(subscriber: &BuffActSubscriber, event: Option<&BattleEvent>) -> bool {
    event.is_some_and(|event| {
        buff_act::registry::runtime_event(
            subscriber.key.definition.opcode,
            &subscriber.act_type,
            subscriber.effect_time,
        ) == Some(event.kind())
    })
}

/// Deals `count` copies of `skill`. Like the official server, the hand is
/// composed after every second card (two fresh rank-1 copies merge), not after
/// a lone last card.
fn deal_cards(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    owner_uid: i64,
    team_type: i32,
    skill_id: i32,
    count: i32,
) -> Option<Vec<RuleOp>> {
    let origin = buff_act::command_origin(subscriber)?;
    let mut ops = Vec::new();
    for dealt in 1..=count {
        ops.push(deal(managers, subscriber, owner_uid, team_type, skill_id)?);
        if dealt % 2 == 0 {
            ops.push(RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent {
                origin,
            })));
        }
    }
    Some(ops)
}

fn deal(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    owner_uid: i64,
    team_type: i32,
    skill_id: i32,
) -> Option<RuleOp> {
    Some(RuleOp::Command(BattleCommand::Card(CardCommand::AddGenerated(
        CardAddGenerated {
            origin: buff_act::command_origin(subscriber)?,
            target_uid: owner_uid,
            skill_id,
            hero_id: Some(managers.entity.model_id(owner_uid)?),
            team_type,
            rank_chain: true,
        },
    ))))
}

pub fn add_self_skill3_card_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
) -> Option<Vec<RuleOp>> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::AddSelfSkill3Card)
        || !fires_on(subscriber, event)
    {
        return None;
    }
    let &[skill, count] = subscriber.args.as_slice() else {
        return None;
    };
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    deal_cards(
        managers,
        subscriber,
        subscriber.owner_uid,
        subscriber.team_type,
        skill,
        count,
    )
}

pub fn consume_buff_add_self_skill3_card_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
) -> Option<Vec<RuleOp>> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::ConsumeBuffAddSelfSkill3Card)
        || !fires_on(subscriber, event)
    {
        return None;
    }
    let &[buff_type, cost, skill] = subscriber.args.as_slice() else {
        return None;
    };
    if !subscriber.owner_alive
        || managers.buff.buff_type_amount(subscriber.owner_uid, buff_type) < cost
    {
        return Some(Vec::new());
    }
    Some(vec![
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
            origin: buff_act::command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            selector: BuffSelector::TypeId(buff_type),
            amount: cost,
            depleted: DepletedBuff::Remove,
        }))),
        deal(
            managers,
            subscriber,
            subscriber.owner_uid,
            subscriber.team_type,
            skill,
        )?,
    ])
}

/// The 949 ColdSaturdayPro `(extra, skill)` the bearer carries from `source_uid`.
fn pro_args(managers: &BattleManagers, bearer_uid: i64, source_uid: i64) -> Option<(i32, i32)> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == bearer_uid
                && feature.source_uid == source_uid
                && buff_act::is_kind(feature, BuffActKind::ColdSaturdayPro)
        })
        .find_map(|feature| match feature.values.as_slice() {
            [_, extra, skill, ..] => Some((*extra, *skill)),
            _ => None,
        })
}

fn attribute(managers: &BattleManagers, uid: i64, attr_id: AttrId) -> i32 {
    managers.attribute.get(uid, attr_id)
        + managers.buff.attribute_delta(uid, attr_id)
        + buff_act::attr_from_entity::active_delta(managers, uid, attr_id)
}

/// "受到仪式威力加成": the scale damage counts Ultimate Might the way an
/// ultimate does.
fn ultimate_might(managers: &BattleManagers, source_uid: i64) -> i32 {
    let might = i64::from(attribute(managers, source_uid, AttrId::UltimateMight));
    let rate = 1000 + i64::from(attribute(managers, source_uid, AttrId::UltimateMightMultiplier));
    (1000 + might * rate / 1000).clamp(0, i64::from(i32::MAX)) as i32
}

/// Set on a bearer whose own round-end hit is lethal: it settles its spend
/// when it falls, after its scales have been handed over.
const FALLING: DefinitionKey = DefinitionKey::new(948, "ColdSaturdayHurtFalling");

/// The teammate that inherits a fallen bearer's scales: alive, on the field and
/// with the highest attack; the front-most one wins a tie.
fn scale_heir(managers: &BattleManagers, pool: &TargetPool, bearer_uid: i64) -> Option<i64> {
    pool.field_allies(bearer_uid)
        .into_iter()
        .filter(|ally| ally.uid != bearer_uid && managers.hp.current(ally.uid) > 0)
        .max_by_key(|ally| {
            (
                managers.origin_attribute(ally.uid, AttrId::Attack),
                std::cmp::Reverse(ally.position),
                std::cmp::Reverse(ally.uid),
            )
        })
        .map(|ally| ally.uid)
}

fn carries_scale(managers: &BattleManagers, uid: i64, source_uid: i64) -> bool {
    managers.buff.active_features(&managers.hp).iter().any(|feature| {
        feature.owner_uid == uid
            && feature.source_uid == source_uid
            && buff_act::is_kind(feature, BuffActKind::ColdSaturdayHurt)
    })
}

/// Whether `uid` stands behind `bearer_uid`, so the round-end pass reaches it later.
fn stands_behind(pool: &TargetPool, uid: i64, bearer_uid: i64) -> bool {
    match (pool.entity(uid), pool.entity(bearer_uid)) {
        (Some(entity), Some(bearer)) => entity.position > bearer.position,
        _ => false,
    }
}

/// One bearer's round-end hit: the marker naming the buff, the genesis hit and
/// ColdSaturdayHurt (num = layers spent). Returns the ops and the damage.
#[allow(clippy::too_many_arguments)]
fn hit_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    bearer_uid: i64,
    buff_uid: i64,
    layers: i32,
    spent: i32,
    pro: Option<(i32, i32)>,
) -> Option<(Vec<RuleOp>, i32)> {
    let &[base, per_layer, _, _] = subscriber.args.as_slice() else {
        return None;
    };
    let source_uid = subscriber.source_uid;
    let rate = base + (per_layer + pro.map_or(0, |(extra, _)| extra)) * layers;
    let origin = buff_act::command_origin(subscriber)?;
    let is_crit = determinism.roll_periodic_origin_crit(
        subscriber.buff_id,
        source_uid,
        bearer_uid,
        damage::crit_chance(source_uid, bearer_uid, pool, managers, &[]),
    );
    let mut formula = DamageFormulaInput::genesis(
        managers.origin_attribute(source_uid, AttrId::Attack),
        rate,
        crate::engine::damage::modifiers::genesis_multiplier(
            managers,
            source_uid,
            bearer_uid,
            crate::engine::damage::modifiers::GenesisSource::Periodic,
        ),
    );
    formula.might = ultimate_might(managers, source_uid);
    formula.is_crit = is_crit;
    formula.crit_multiplier = if is_crit {
        damage::crit_damage_multiplier(source_uid, bearer_uid, pool, managers)
    } else {
        1000
    };
    let trace = calculate_genesis(formula);
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "cold saturday hurt bearer={bearer_uid} source={source_uid} layers={layers} pro={pro:?} rate={rate} might={} crit={is_crit}/{} trace={trace:?}",
            formula.might, formula.crit_multiplier,
        );
    }
    let amount = trace.amount;
    let opcode = subscriber.key.definition.opcode;
    let mut ops = vec![RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
        target_uid: bearer_uid,
        effect_type: EffectType::None as i32,
        effect_num: subscriber.buff_id,
        buff_act_id: opcode,
        team_type: 0,
    })];
    if amount > 0 {
        ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
            origin,
            source_uid,
            target_uid: bearer_uid,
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
                buff_act_id: opcode,
                buff_uid,
                hurt_effect_type: if is_crit {
                    EffectType::Origincrit as i32
                } else {
                    EffectType::Origindamage as i32
                },
                display_amount: Some(amount),
            }),
        }))));
    }
    ops.push(RuleOp::EffectMarker(crate::engine::skill::rule::output::EffectMarker {
        target_uid: bearer_uid,
        effect_type: EffectType::Coldsaturdayhurt as i32,
        effect_num: spent,
        effect_num1: None,
        config_effect: 0,
        reserve_id: None,
        reserve_str: Some(source_uid.to_string()),
    }));
    Some((ops, amount))
}

/// What a settled hit spends: the source's 蛇巢 (or, under 949, its cards),
/// then the bearer's scales.
fn spend_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    bearer_uid: i64,
    scale: BuffSelector,
    spent: i32,
    pro: Option<(i32, i32)>,
) -> Option<Vec<RuleOp>> {
    let &[_, _, _, nest] = subscriber.args.as_slice() else {
        return None;
    };
    let source_uid = subscriber.source_uid;
    let origin = buff_act::command_origin(subscriber)?;
    let mut ops = match pro {
        Some((_, skill)) => {
            let team_type = pool.team_type(source_uid)?;
            deal_cards(managers, subscriber, source_uid, team_type, skill, spent)?
        }
        None => vec![RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid,
            target_uid: source_uid,
            buff_id: nest,
            amount: Some(spent),
            occurrences: 1,
            child_uid_reservations: 0,
            extra_rounds: 0,
        })))],
    };
    ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
        origin,
        target_uid: bearer_uid,
        selector: scale,
        amount: spent,
        depleted: DepletedBuff::Remove,
    }))));
    Some(ops)
}

fn spent_layers(lose: i32, layers: i32, pro: Option<(i32, i32)>) -> i32 {
    if pro.is_some() { layers } else { lose.min(layers) }
}

/// What a bearer's scales do when it dies: they move to its heir, or under the
/// ultimate's 949 they turn into cards for the source.
///
/// A bearer that fell to its own round-end hit hands over everything it carried
/// and only then settles that hit's spend; an heir that carried no scale and
/// stands behind it settles the inherited ones in the same round end, as the
/// official pass reaches it afterwards (0132 capture, round 000258: 2077 kills
/// -1, its 3 scales go to -2, 蛇巢 +1, -1 goes 3 → 2, then -2 takes 3278).
fn exit_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    dead_uid: i64,
) -> Option<Vec<RuleOp>> {
    let bearer_uid = subscriber.owner_uid;
    let source_uid = subscriber.source_uid;
    let layers = subscriber.amount;
    if dead_uid != bearer_uid || source_uid == 0 || layers <= 0 {
        return Some(Vec::new());
    }
    let &[_, _, lose, _] = subscriber.args.as_slice() else {
        return None;
    };
    let origin = buff_act::command_origin(subscriber)?;
    if let Some((_, skill)) = pro_args(managers, bearer_uid, source_uid) {
        let team_type = pool.team_type(source_uid)?;
        let mut ops = vec![
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                origin,
                target_uid: bearer_uid,
                selector: BuffSelector::Uid(subscriber.buff_uid),
                amount: layers,
                depleted: DepletedBuff::Remove,
            }))),
            RuleOp::EffectMarker(crate::engine::skill::rule::output::EffectMarker {
                target_uid: bearer_uid,
                effect_type: EffectType::Coldsaturdayhurt as i32,
                effect_num: layers,
                effect_num1: None,
                config_effect: 0,
                reserve_id: None,
                reserve_str: Some(source_uid.to_string()),
            }),
        ];
        ops.extend(deal_cards(managers, subscriber, source_uid, team_type, skill, layers)?);
        return Some(ops);
    }
    let heir_uid = scale_heir(managers, pool, bearer_uid);
    let mut ops = Vec::new();
    if let Some(heir_uid) = heir_uid {
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid,
            target_uid: heir_uid,
            buff_id: subscriber.buff_id,
            amount: Some(layers),
            occurrences: 1,
            child_uid_reservations: 0,
            extra_rounds: 0,
        }))));
    }
    let falling = !managers.can_fire_buff_act(bearer_uid, subscriber.buff_uid, FALLING, 1);
    if !falling {
        return Some(ops);
    }
    ops.extend(spend_ops(
        managers,
        pool,
        subscriber,
        bearer_uid,
        BuffSelector::Uid(subscriber.buff_uid),
        lose.min(layers),
        None,
    )?);
    if let Some(heir_uid) = heir_uid.filter(|&heir_uid| {
        stands_behind(pool, heir_uid, bearer_uid) && !carries_scale(managers, heir_uid, source_uid)
    }) {
        let pro = pro_args(managers, heir_uid, source_uid);
        let spent = spent_layers(lose, layers, pro);
        let (hit, _) = hit_ops(managers, pool, determinism, subscriber, heir_uid, 0, layers, spent, pro)?;
        ops.extend(hit);
        ops.extend(spend_ops(
            managers,
            pool,
            subscriber,
            heir_uid,
            BuffSelector::ExactId(subscriber.buff_id),
            spent,
            pro,
        )?);
    }
    Some(ops)
}

/// 948's ops in their frames. A hand-over on death is written into the step that
/// dealt the fatal blow, as officially (Buffadd and its marker sit beside the hit);
/// the round-end hit, and what a bearer that fell to it settles, keep their own step.
pub fn cold_saturday_hurt_scoped_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
) -> Option<Vec<buff_act::BuffActRuleOp>> {
    let beside_the_blow = matches!(event, Some(BattleEvent::EntityDied(_)))
        && managers.can_fire_buff_act(subscriber.owner_uid, subscriber.buff_uid, FALLING, 1);
    Some(
        cold_saturday_hurt_ops(managers, pool, determinism, subscriber, event)?
            .into_iter()
            .map(if beside_the_blow {
                buff_act::BuffActRuleOp::causing
            } else {
                buff_act::BuffActRuleOp::subscriber_from_applier
            })
            .collect(),
    )
}

pub fn cold_saturday_hurt_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
) -> Option<Vec<RuleOp>> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::ColdSaturdayHurt) {
        return None;
    }
    if let Some(BattleEvent::EntityDied(death)) = event {
        return exit_ops(managers, pool, determinism, subscriber, death.target_uid);
    }
    if !fires_on(subscriber, event) {
        return None;
    }
    let &[_, _, lose, _] = subscriber.args.as_slice() else {
        return None;
    };
    let bearer_uid = subscriber.owner_uid;
    let source_uid = subscriber.source_uid;
    if source_uid == 0 || !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let layers = subscriber.amount.max(1);
    let pro = pro_args(managers, bearer_uid, source_uid);
    let spent = spent_layers(lose, layers, pro);
    let (mut ops, amount) = hit_ops(
        managers,
        pool,
        determinism,
        subscriber,
        bearer_uid,
        subscriber.buff_uid,
        layers,
        spent,
        pro,
    )?;
    if pro.is_none() && amount >= managers.hp.current(bearer_uid) {
        ops.insert(
            0,
            RuleOp::MarkBuffActFired {
                owner_uid: bearer_uid,
                buff_uid: subscriber.buff_uid,
                key: FALLING,
            },
        );
        return Some(ops);
    }
    ops.extend(spend_ops(
        managers,
        pool,
        subscriber,
        bearer_uid,
        BuffSelector::Uid(subscriber.buff_uid),
        spent,
        pro,
    )?);
    Some(ops)
}

#[cfg(test)]
mod tests;
