//! 除厄 (act 899 "ProtectTargetUseSkill", from 梁月's 守福于内). Argument: the skill the buff's
//! source casts (驱祟在外 at the buff's rank: 壹/贰/叁).
//!
//! Skill text: when the holder attacks, is attacked, or the round ends, 梁月 casts that skill at
//! the attack target, the attacker, or the enemy with the lowest HP; a successful cast takes one
//! round off the buff's remaining time, a failed one does not. In the official capture of
//! 2026-12-12 the cast is a nested step under the buff and the buff is removed as soon as its
//! last round is spent.
//!
//! The official captures of 2026-12-12/13 (ten casts) also show:
//! - "round end" is the end of the whole round: after the enemies act and the universal cards
//!   clear, just before the round number changes; never at the end of the player's turn;
//! - the cast is an extra action: 纸信圈儿's force field spends 2 灵光 on it and the memory
//!   psychube 434211 counts it;
//! - the holder's extra actions are attacks too (梁月's own 八灵震慴 sets it off), but 除厄's
//!   own casts never set off 除厄 again.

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
        action::{SkillInvocation, SkillPhase, SkillRequest, SkillTarget, SkillTrigger},
        condition::extra::ExtraSkillKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::{TargetPool, TargetResolver},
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
        // The holder's own attack, extra actions included, but not a cast made by 除厄.
        BattleEvent::AllyAction(action)
            if action.source_uid == holder
                && action.is_attack
                && action.trigger != SkillTrigger::ProtectTarget =>
        {
            action
                .attack_target_uid
                .or(action.primary_target_uid)
                .unwrap_or(action.target_uid)
        }
        // Being attacked: once per enemy action, read with its hit passives; the registry holds
        // the cast until the action closes, after the action's other reactions.
        BattleEvent::SkillAction(action)
            if action.phase == SkillPhase::HitPassives
                && action.is_attack
                && is_enemy(action.source_uid)
                && action.attacked_target_uids.contains(&holder) =>
        {
            action.source_uid
        }
        BattleEvent::BuffsSettled(_) | BattleEvent::Kind(EventKind::RoundEndFinalSettlement) => {
            match pool
                .entities()
                .map(|entity| entity.uid)
                .filter(|uid| is_enemy(*uid) && managers.hp.current(*uid) > 0)
                .min_by_key(|uid| managers.hp.current(*uid))
            {
                Some(weakest) => weakest,
                // No enemy left to strike: nothing happens and the buff keeps its time.
                None => return Some(Vec::new()),
            }
        }
        _ => return Some(Vec::new()),
    };
    // A target the attack has just killed hands the cast on like a played card's target
    // (official capture of 2026-12-13: 洛伦兹蝴蝶's finisher on -1, 除厄 strikes -2).
    let target = if managers.hp.current(target) > 0 {
        target
    } else {
        match TargetResolver::retarget_stale_explicit(caster, target, pool, managers) {
            Some(replacement) => replacement,
            None => return Some(Vec::new()),
        }
    };
    if !is_enemy(target) || managers.hp.current(target) <= 0 {
        return Some(Vec::new());
    }
    let Some(remaining) = managers
        .buff
        .snapshot(holder, subscriber.buff_uid)
        .map(|buff| buff.duration.unwrap_or_default())
    else {
        return Some(Vec::new());
    };
    if remaining <= 0 {
        return Some(Vec::new());
    }

    let mut cast: SkillInvocation = SkillRequest {
        source_uid: caster,
        skill_id: *skill_id,
    }
    .into();
    cast.target = SkillTarget::Explicit(target);
    cast.extra_skill_kind = Some(ExtraSkillKind::ExtraAction);
    cast.trigger = SkillTrigger::ProtectTarget;
    let origin = super::command_origin(subscriber)?;
    let spend = if remaining <= 1 {
        // The last round spent: the BUFFDEL carries duration 0, as officially (1554 rounds 1, 3,
        // 9, 10); a plain trigger removal would keep the 1.
        BuffCommand::RemoveDetonated(BuffRemove {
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

/// The cast and the time it costs, as framed officially: both steps come from 梁月 (the buff's
/// applier) to the holder, and the duration change is a sibling step after the cast's own.
pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    Some(
        rule_ops(managers, pool, subscriber, event)?
            .into_iter()
            .map(|op| {
                let separate = matches!(op, RuleOp::Command(_));
                super::BuffActRuleOp {
                    group_with_siblings: !separate,
                    ..super::BuffActRuleOp::subscriber_from_applier(op)
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
