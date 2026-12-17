use sonettobuf::effect_type_enum::EffectType;

#[cfg(test)]
mod tests;

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        buff::{BuffCommand, BuffGrant, BuffSetState},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{
            CommandOrigin, RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        match behavior.spec.kind {
            BehaviorKind::OriginDamageFromInjuryBankBuff => damage(context, behavior, origin),
            BehaviorKind::RealDamageSelfAndAddBuffToTarget => {
                let (loss_permille, buff_id) = self_loss_args(behavior)?;
                let amount = context.managers.hp.max(context.source_uid) * loss_permille / 1000;
                Some(vec![
                    RuleOp::Command(BattleCommand::Hp(HpCommand::PayCost(HpLoss {
                        origin,
                        source_uid: context.source_uid,
                        target_uid: context.source_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        hurt: Some(HurtInfoData {
                            from_uid: context.source_uid,
                            is_crit: false,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: context.active_skill_id,
                            skill_id: context.active_skill_id,
                            damage_from: HurtDamageFromType::SkillEffect,
                            buff_act_id: 0,
                            buff_uid: 0,
                            hurt_effect_type: EffectType::Origindamage as i32,
                            display_amount: None,
                        }),
                    }))),
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                        origin,
                        source_uid: context.source_uid,
                        target_uid: context.target_uid,
                        buff_id,
                        amount: None,
                        occurrences: 1,
                        child_uid_reservations: 0,
                        extra_rounds: 0,
                    }))),
                ])
            }
            BehaviorKind::ClearInjuryBankBuffOriginDamage => {
                let [permille, clear, _] = behavior.args.as_slice() else {
                    return None;
                };
                if *permille < 0 {
                    return None;
                }
                let Some((feature, state)) =
                    crate::engine::skill::buff_act::injury_bank::feature_state(
                        context.managers,
                        context.source_uid,
                    )
                else {
                    return Some(Vec::new());
                };
                let mut ops = Vec::with_capacity(2);
                if *clear != 0 {
                    ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(
                        BuffSetState {
                            ex_info: None,
                            origin,
                            target_uid: context.source_uid,
                            buff_uid: feature.buff_uid,
                            params: Some(format!("{}#0#{}", feature.act_id()?, state.cap)),
                            act_info: None,
                        },
                    ))));
                }
                let amount = state.current * *permille / 1000;
                if amount > 0 {
                    ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                        HpLoss {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.target_uid,
                            amount,
                            config_effect: behavior.config_effect,
                            hurt: Some(HurtInfoData {
                                from_uid: context.source_uid,
                                is_crit: false,
                                career_restraint: false,
                                reduce_hp: 0,
                                effect_id: context.active_skill_id,
                                skill_id: context.active_skill_id,
                                damage_from: HurtDamageFromType::SkillEffect,
                                buff_act_id: 0,
                                buff_uid: 0,
                                hurt_effect_type: EffectType::Origindamage as i32,
                                display_amount: None,
                            }),
                        },
                    ))));
                }
                Some(ops)
            }
            _ => None,
        }
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: Vec::new(),
            buffs: matches!(
                behavior.spec.kind,
                BehaviorKind::RealDamageSelfAndAddBuffToTarget
            )
            .then(|| behavior.arg(1))
            .flatten()
            .into_iter()
            .collect(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }
}

pub(super) struct ReceivedHealDamage;

impl BehaviorHandler for ReceivedHealDamage {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if !matches!(
            context.event,
            Some(BattleEvent::HpHealed { target_uid, .. }) if *target_uid == context.source_uid
        ) {
            return Some(Vec::new());
        }
        damage(context, behavior, super::command_origin(behavior)?)
    }
}

fn self_loss_args(behavior: &ParsedBehavior) -> Option<(i32, i32)> {
    if behavior.raw_arity != 2 {
        return None;
    }
    let loss_permille = behavior.arg(0)?;
    let buff_id = behavior.arg(1)?;
    (loss_permille > 0 && buff_id > 0).then_some((loss_permille, buff_id))
}

pub(super) fn supports_self_loss(behavior: &ParsedBehavior) -> bool {
    self_loss_args(behavior).is_some()
}

pub(super) fn supports_damage(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [rate] if *rate > 0)
}

fn damage(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
) -> Option<Vec<RuleOp>> {
    let [permille] = behavior.args.as_slice() else {
        return None;
    };
    if *permille <= 0 {
        return None;
    }
    // Genesis damage: the stored 移情 × rate, floored, then scaled by the genesis modifiers of
    // both sides (official 1128, 10-4: stored 287 → 344 hits the minions for 368 and the boss,
    // under 被动增益's 519#1000, for 712 — ×1.07 and ×2.07; stored 572 → 686: 734 and 1420).
    let multiplier = crate::engine::damage::modifiers::genesis_multiplier(
        context.managers,
        context.source_uid,
        context.target_uid,
        crate::engine::damage::modifiers::GenesisSource::Direct,
    );
    let amount =
        crate::engine::skill::buff_act::injury_bank::state(context.managers, context.source_uid)
            .map(|state| {
                let share = i64::from(state.current) * i64::from(*permille) / 1000;
                i32::try_from(share * i64::from(multiplier) / 1000).unwrap_or(i32::MAX)
            })
            .unwrap_or_default();
    if amount <= 0 {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
        HpLoss {
            origin,
            source_uid: context.source_uid,
            target_uid: context.target_uid,
            amount,
            config_effect: behavior.config_effect,
            hurt: Some(HurtInfoData {
                from_uid: context.source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: context.active_skill_id,
                skill_id: context.active_skill_id,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: None,
            }),
        },
    )))])
}
