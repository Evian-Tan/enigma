//! Battle-table triggers (`trigger` / `trigger_action`) answered inside a drain.
//!
//! Official 0056 (20811, boss 281101 entering bar 2): after the bar's 125 and the 510 passives,
//! each action of trigger 2220002 is its own step under the hitting card: 999 (action id, target
//! -99999) with the Summon's 86, the summon's entry reactions as sibling steps, then the Prompt's
//! 999 step, before the card's remaining effects.

use super::*;
use crate::engine::{
    fight::{
        rules::DEFENDER_SIDE_UID,
        trigger::{TriggerAction, TriggerActionKind},
    },
    manager::entity::{EntityCommand, EntityOperation},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

const TRIGGER_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "BattleTrigger"),
};

/// Queued after an HP-bar change's own reactions: that bar's `MonsterHPChange` triggers.
pub(super) fn segment_followup(
    event: &BattleEvent,
    parent_path: Option<&[usize]>,
) -> Option<QueuedOp> {
    let BattleEvent::HpSegmentAdvanced {
        target_uid,
        segment,
        ..
    } = event
    else {
        return None;
    };
    Some(QueuedOp {
        op: RuleOp::HpSegmentTriggers {
            target_uid: *target_uid,
            segment: *segment,
        },
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: None,
        parent_path: parent_path.map(<[usize]>::to_vec),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    })
}

/// Expands the bar's triggers into one queued action each, in table order.
pub(super) fn expand_segment(
    managers: &BattleManagers,
    context: TargetContext,
    queue: &mut VecDeque<QueuedOp>,
    trigger: &SkillOpTrigger,
    parent_path: Option<FramePath>,
    target_uid: i64,
    segment: i32,
) {
    let Some(model_id) = managers.entity.model_id(target_uid) else {
        return;
    };
    let actions = match managers
        .catalog()
        .hp_segment_actions(context.battle_id, model_id, segment)
    {
        Ok(actions) => actions,
        Err(error) => {
            tracing::warn!(
                target: "battle::engine::fight::trigger",
                battle_id = context.battle_id,
                model_id,
                segment,
                ?error,
                "invalid HP-bar trigger; skipped"
            );
            return;
        }
    };
    prepend(
        queue,
        actions.into_iter().map(|action| QueuedOp {
            op: RuleOp::BattleTriggerAction {
                action,
                summoner_uid: target_uid,
            },
            trigger: trigger.clone(),
            skill_execution: None,
            frame_path: None,
            parent_path: parent_path.clone(),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        }),
    );
}

/// One action opens its own step under the causing frame: the 999 marker, then a Summon's
/// monster (on its own side, at the configured position), whose entry reactions follow as
/// sibling steps before the next action.
pub(super) fn open_action(
    managers: &BattleManagers,
    frames: &mut [SemanticFrame],
    queue: &mut VecDeque<QueuedOp>,
    trigger: &SkillOpTrigger,
    parent_path: &[usize],
    action: TriggerAction,
    summoner_uid: i64,
) {
    let path = push_child(
        frames,
        parent_path,
        FrameOwner::EventRule,
        frame_trigger(trigger),
    );
    let mut ops = vec![action.rule_op()];
    if let TriggerActionKind::Summon { model_id, position } = action.kind {
        if managers.combat_position_available(summoner_uid, position) {
            ops.push(RuleOp::Command(BattleCommand::Entity(EntityCommand {
                origin: TRIGGER_ORIGIN,
                source_uid: summoner_uid,
                target_uid: DEFENDER_SIDE_UID,
                operation: EntityOperation::SummonCombatant { model_id, position },
            })));
            ops.push(RuleOp::CompleteCombatantSummons(Vec::new()));
        } else {
            tracing::warn!(
                target: "battle::engine::fight::trigger",
                trigger_id = action.trigger_id,
                action_id = action.action_id,
                model_id,
                position,
                "trigger summon position is taken; summon skipped"
            );
        }
    }
    prepend(
        queue,
        ops.into_iter().map(|op| QueuedOp {
            op,
            trigger: trigger.clone(),
            skill_execution: None,
            frame_path: Some(path.clone()),
            parent_path: Some(parent_path.to_vec()),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::EventRule),
            subscriber: None,
            caster_frame: None,
        }),
    );
}
