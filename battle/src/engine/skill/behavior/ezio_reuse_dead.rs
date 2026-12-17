//! 100009 EzioReuseDead `skill#per_round` (艾吉奥, 1001+2002 gear passives).
//!
//! "己方队伍行动后若有任意目标退场，对生命百分比最低的敌方目标释放【行于黑暗】，
//! 本次攻击视为1次追击（每回合最多触发N次）": after an allied action that
//! killed, 艾吉奥 casts `skill` as a follow-up at the living enemy with the
//! lowest HP share. The per-round cap becomes the slot's round limit.

use crate::engine::{
    event::payload::BattleEvent,
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        condition::extra::ExtraSkillKind,
        effect::ParsedBehavior,
        rule::output::RuleOp,
    },
};

pub(super) struct Handler;

pub fn supports_arguments(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [skill, per_round] if *skill > 0 && *per_round > 0)
}

/// The cap per round the behavior carries as its second argument.
pub(crate) fn round_limit(behavior: &ParsedBehavior) -> Option<i32> {
    (behavior.spec.kind == BehaviorKind::EzioReuseDead)
        .then(|| behavior.args.get(1).copied())
        .flatten()
        .filter(|limit| *limit > 0)
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let &[skill_id, _] = behavior.args.as_slice() else {
            return None;
        };
        let Some(BattleEvent::AllyAction(action)) = context.event else {
            return Some(Vec::new());
        };
        if action.kill_count <= 0 {
            return Some(Vec::new());
        }
        let managers = context.managers;
        let Some(target_uid) = context
            .pool
            .field_enemies(context.source_uid)
            .into_iter()
            .filter(|enemy| managers.hp.current(enemy.uid) > 0)
            // A unit chosen last (705, 4-13's mechanism units) is not a reuse target: officially
            // the reuse does not fire when only they remain (capture 0021, waves 2 and 3).
            .filter(|enemy| {
                !managers.buff.has_buff_act_kind(
                    enemy.uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::SelectLast,
                )
            })
            .min_by(|left, right| {
                let share = |uid| {
                    (
                        i64::from(managers.hp.current(uid)),
                        i64::from(managers.hp.max(uid).max(1)),
                    )
                };
                let ((left_hp, left_max), (right_hp, right_max)) = (share(left.uid), share(right.uid));
                (left_hp * right_max)
                    .cmp(&(right_hp * left_max))
                    .then_with(|| left.position.cmp(&right.position))
                    .then_with(|| left.uid.cmp(&right.uid))
            })
            .map(|enemy| enemy.uid)
        else {
            return Some(Vec::new());
        };
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: context.source_uid,
            skill_id,
        }
        .into();
        invocation.target = SkillTarget::Explicit(target_uid);
        invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
        invocation.mode = SkillExecutionMode::Active;
        Some(vec![RuleOp::Skill(invocation)])
    }
}
