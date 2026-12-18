use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    entity::attr::AttrId,
    manager::{
        card::{CardCommand, CardConsumeForEffect, CardConsumptionKind},
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

/// 60099 DelCardAndDamage, `60099#<trap card skill>#_#_#_#<attr>#<rate ‰>` (8-18 精准牵制
/// `60099#222102#1#30#4#101#100`): every 【炸弹陷阱】 card (skill 222102) in the player's hand
/// goes off. Those cards leave (one CARDREMOVE naming their slots, then a DELCARDANDDAMAGE marker)
/// and each hero on the field takes genesis damage of trap count × its own max HP × rate.
/// Official 0540 R2: one 222102 card in slot 7, 1022 / 818 / 931 / 899 = 10% of each max HP,
/// written as damage shields absorb (configEffect 60099, the casting skill as skillId); casts with
/// no 222102 card in hand (the second one that round, R3, R8 — cards merely 封锁-enchanted do
/// not count) write nothing.
pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [skill, _, _, _, attr, rate]
        if *skill > 0 && *rate > 0 && AttrId::from_raw(*attr) == Some(AttrId::Hp))
}

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [trap_skill, _, _, _, _, rate] = behavior.args.as_slice() else {
            return None;
        };
        // The player's hand is the only one that holds traps.
        if crate::engine::fight::rules::Side::Attacker.is(context.source_team) {
            return Some(Vec::new());
        }
        let traps = context
            .managers
            .card
            .hand()
            .iter()
            .enumerate()
            .filter(|(_, card)| card.skill_id == Some(*trap_skill))
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        if traps.is_empty() {
            return Some(Vec::new());
        }
        let origin = super::command_origin(behavior)?;
        let count = i64::try_from(traps.len()).unwrap_or(i64::MAX);
        let mut ops = vec![
            RuleOp::Command(BattleCommand::Card(CardCommand::ConsumeForEffect(
                CardConsumeForEffect {
                    origin,
                    owner_uid: 0,
                    indices: traps,
                    kind: CardConsumptionKind::Trap,
                },
            ))),
            RuleOp::EffectMarker(crate::engine::skill::rule::output::EffectMarker {
                target_uid: 0,
                effect_type: EffectType::Delcardanddamage as i32,
                effect_num: 0,
                effect_num1: None,
                config_effect: 0,
                reserve_id: None,
                reserve_str: None,
            }),
        ];
        for target in context.pool.field_enemies(context.source_uid) {
            if context.managers.hp.current(target.uid) <= 0 {
                continue;
            }
            let amount = i64::from(context.managers.hp.max(target.uid)) * count * i64::from(*rate)
                / 1000;
            let Ok(amount) = i32::try_from(amount) else {
                continue;
            };
            if amount <= 0 {
                continue;
            }
            ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
                origin,
                source_uid: context.source_uid,
                target_uid: target.uid,
                amount,
                config_effect: behavior.spec.key.opcode,
                effect_kind: DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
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
                },
                leech: None,
            }))));
        }
        Some(ops)
    }
}
