//! 60351 ShieldOriginDamage `60351#<permille>`: the caster drops its own shields and deals
//! `permille`‰ of the shield value left as Origin damage to the skill's target.
//!
//! 14-12 / 14-13 空铠甲's 驱逐 119401136 (`60351#1500`, capture 2223): after its AoE the
//! caster's shield 119401132 with 8023 left is removed, then the main target takes
//! 8023 × 1.5 = 12034 Origin damage, which the target's own shield absorbs first
//! (R4: the 炼金容器 shield took 501, HP lost the rest).

use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [permille] if *permille > 0)
}

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if !supports(behavior) {
            return None;
        }
        let origin = super::command_origin(behavior)?;
        let source_uid = context.source_uid;
        let shield = context.managers.hp.shield(source_uid);
        let mut ops = context
            .managers
            .buff
            .shield_buff_uids(source_uid)
            .into_iter()
            .map(|buff_uid| {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    origin,
                    target_uid: source_uid,
                    selector: BuffRemoveSelector::Uid(buff_uid),
                })))
            })
            .collect::<Vec<_>>();
        let amount = i64::from(shield) * i64::from(behavior.args[0]) / 1000;
        let amount = i32::try_from(amount).unwrap_or(i32::MAX);
        if amount > 0 && context.target_uid != 0 {
            ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::PayCost(HpLoss {
                origin,
                source_uid,
                target_uid: context.target_uid,
                amount,
                config_effect: behavior.config_effect,
                hurt: Some(HurtInfoData {
                    from_uid: source_uid,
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
            }))));
        }
        Some(ops)
    }
}
