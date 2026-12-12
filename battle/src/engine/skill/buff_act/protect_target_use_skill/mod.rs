//! 除厄 (act 899 "ProtectTargetUseSkill", from 梁月's 守福于内). Argument: the skill the buff's
//! source casts (驱祟在外 at the buff's rank: 壹/贰/叁).
//!
//! Skill text: when the holder attacks, is attacked, or the round ends, 梁月 casts that skill at
//! the attack target, the attacker, or the enemy with the lowest HP; a successful cast takes one
//! round off the buff's remaining time, a failed one does not. In the official capture of
//! 2026-12-12 the cast is a nested step under the buff and the buff is removed as soon as its
//! last round is spent.

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{
            BuffChangeDuration, BuffCommand, BuffDurationSelector, BuffRemove,
            BuffRemoveSelector, BuffSelector,
        },
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [skill_id] if *skill_id > 0)
}

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let [skill_id] = subscriber.args.as_slice() else {
        return None;
    };
    let holder = subscriber.owner_uid;
    let caster = subscriber.source_uid;
    if managers.hp.current(holder) <= 0 || managers.hp.current(caster) <= 0 {
        return Some(Vec::new());
    }
    let is_enemy = |uid: i64| uid != 0 && pool.source_is_attacker(uid) != pool.source_is_attacker(holder);
    let target = match event {
        // The holder's own attack: an actively used card or ultimate, not a triggered cast
        // (this buff's own follow-up included).
        BattleEvent::AllyAction(action)
            if action.source_uid == holder
                && action.is_attack
                && action.extra_skill_kind == 0
                && matches!(
                    action.mode,
                    SkillExecutionMode::Active | SkillExecutionMode::DirectBig
                ) =>
        {
            action
                .attack_target_uid
                .or(action.primary_target_uid)
                .unwrap_or(action.target_uid)
        }
        BattleEvent::Hit(hit) if hit.target_uid == holder && is_enemy(hit.source_uid) => {
            hit.source_uid
        }
        BattleEvent::Kind(EventKind::RoundEnd) => pool
            .entities()
            .map(|entity| entity.uid)
            .filter(|uid| is_enemy(*uid) && managers.hp.current(*uid) > 0)
            .min_by_key(|uid| managers.hp.current(*uid))?,
        _ => return Some(Vec::new()),
    };
    if !is_enemy(target) || managers.hp.current(target) <= 0 {
        return Some(Vec::new());
    }
    let remaining = managers
        .buff
        .snapshot(holder, subscriber.buff_uid)?
        .duration
        .unwrap_or_default();
    if remaining <= 0 {
        return Some(Vec::new());
    }

    let mut cast: SkillInvocation = SkillRequest {
        source_uid: caster,
        skill_id: *skill_id,
    }
    .into();
    cast.target = SkillTarget::Explicit(target);
    let origin = super::command_origin(subscriber)?;
    let spend = if remaining <= 1 {
        BuffCommand::RemoveAfterTrigger(BuffRemove {
            origin,
            target_uid: holder,
            selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
        })
    } else {
        BuffCommand::ChangeDuration(BuffChangeDuration {
            origin,
            target_uid: holder,
            selector: BuffDurationSelector::Buff(BuffSelector::Uid(subscriber.buff_uid)),
            delta: -1,
        })
    };
    Some(vec![
        RuleOp::Skill(cast),
        RuleOp::Command(BattleCommand::Buff(spend)),
    ])
}

#[cfg(test)]
mod tests;
