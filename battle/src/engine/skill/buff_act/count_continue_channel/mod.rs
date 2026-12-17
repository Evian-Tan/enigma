use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector, BuffSetState},
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [skill_id, 1, target_code, initial_count]
        if *skill_id > 0 && *target_code > 0 && *initial_count > 0)
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::CountContinueChannel) {
        return None;
    }
    let [skill_id, step @ 1, target_code, _] = subscriber.args.as_slice() else {
        return None;
    };
    let remaining = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?
        .ex_info
        .unwrap_or_default();
    // A fallen caster's channel stays where it was (3100 in the 12-12 15:15 capture).
    if !subscriber.owner_alive || managers.hp.current(subscriber.owner_uid) <= 0 {
        return Some(Vec::new());
    }
    match event.kind() {
        // Each round the remaining count drops by the step.
        EventKind::RoundEndAfterFinalSettlement => {
            if remaining <= 0 {
                return Some(Vec::new());
            }
            Some(vec![RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(
                BuffSetState {
                    origin: super::command_origin(subscriber)?,
                    target_uid: subscriber.owner_uid,
                    buff_uid: subscriber.buff_uid,
                    ex_info: Some(remaining.saturating_sub(*step).max(0)),
                    params: None,
                    act_info: None,
                },
            )))])
        }
        // A count that reached zero, by the round-end step or cut short by 60095, casts at
        // the next round start and then leaves: 8-19 杂学炼金术 cut 预备开火 to 0 in round 3
        // and 找准靶心 fired at the round-4 start, followed by the channel's removal (official
        // capture 12-14 15:28).
        EventKind::RoundStart => {
            if remaining > 0 {
                return Some(Vec::new());
            }
            let origin = super::command_origin(subscriber)?;
            let mut invocation = SkillInvocation::from(SkillRequest {
                source_uid: subscriber.owner_uid,
                skill_id: *skill_id,
            });
            invocation.target = SkillTarget::LogicRule(*target_code);
            invocation.mode = SkillExecutionMode::Active;
            Some(vec![
                RuleOp::Skill(invocation),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    origin,
                    target_uid: subscriber.owner_uid,
                    selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
                }))),
            ])
        }
        _ => Some(Vec::new()),
    }
}

/// The round-start cast frames like 731: the cast in the channel's own step, the removal
/// in a separate step of the same subscriber (8-19 official capture).
pub fn scoped_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    let ops = rule_ops(managers, subscriber, event)?;
    if event.kind() == EventKind::RoundStart {
        return Some(
            ops.into_iter()
                .enumerate()
                .map(|(index, op)| match index {
                    0 => super::BuffActRuleOp::subscriber(op),
                    _ => super::BuffActRuleOp::separate_subscriber_from_owner(op),
                })
                .collect(),
        );
    }
    let definition =
        super::registry::find(subscriber.key.definition.opcode, &subscriber.act_type)?;
    Some(super::scoped_rule_ops(
        definition.runtime.frame_scope,
        definition.runtime.frame_source,
        ops,
    ))
}

#[cfg(test)]
mod tests;
