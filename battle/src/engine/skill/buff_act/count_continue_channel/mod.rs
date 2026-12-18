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
            Some(spent_ops(
                origin,
                subscriber.owner_uid,
                subscriber.buff_uid,
                *skill_id,
                SkillTarget::LogicRule(*target_code),
            ))
        }
        _ => Some(Vec::new()),
    }
}

/// The spent channel's cast and its removal. Officially the removal's BUFFDEL reads
/// configEffect 0 (2332 round 2, 31000443).
fn spent_ops(
    origin: crate::engine::skill::rule::CommandOrigin,
    owner_uid: i64,
    buff_uid: i64,
    skill_id: i32,
    target: SkillTarget,
) -> Vec<RuleOp> {
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: owner_uid,
        skill_id,
    });
    invocation.target = target;
    invocation.mode = SkillExecutionMode::Active;
    vec![
        RuleOp::Skill(invocation),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin: crate::engine::skill::rule::CommandOrigin {
                key: crate::engine::skill::rule::DefinitionKey::new(0, "CountContinueChannelSpent"),
                ..origin
            },
            target_uid: owner_uid,
            selector: BuffRemoveSelector::Uid(buff_uid),
        }))),
    ]
}

/// The cast target: the channel's code picks the main target of a group spell (see
/// `keep_group_target`), otherwise it is the spell's target rule.
fn cast_target(
    managers: &BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    owner_uid: i64,
    skill_id: i32,
    code: i32,
) -> SkillTarget {
    if managers.catalog().skill_logic_target(skill_id)
        == Some(crate::engine::skill::target::request::ALL_ENEMIES_TARGET_CODE)
        && let Some(&main_target) = crate::engine::skill::target::TargetResolver::resolve(
            &crate::engine::skill::target::TargetRequest {
                code,
                raw: Vec::new(),
            },
            skill_id,
            owner_uid,
            pool,
            determinism,
            Some(managers),
            crate::engine::skill::target::TargetContext::default(),
        )
        .first()
    {
        return SkillTarget::Explicit(main_target);
    }
    SkillTarget::LogicRule(code)
}

/// A count spent by 60094 (`-1` from a spell) casts at once and the channel leaves, inside the
/// spell that spent it: 0016 round 2, 喀嚓喀嚓's spell made 天使娜娜's 31000523 cast 餍足的一餐,
/// whose 60094 took 欢颂 to 0, and 天使的邀约 hit -3 in that same step before the removal.
/// (60095 is different: 8-19's 预备开火 cut to 0 fired at the next round start.)
pub(crate) fn spent_by_reduction_ops(
    managers: &BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    owner_uid: i64,
    buff_uid: i64,
    origin: crate::engine::skill::rule::CommandOrigin,
) -> Vec<RuleOp> {
    let Some(feature) = managers
        .buff
        .active_features_where(&managers.hp, |act, _, _| act == Some(838))
        .into_iter()
        .find(|feature| feature.owner_uid == owner_uid && feature.buff_uid == buff_uid)
    else {
        return Vec::new();
    };
    let [_, skill_id, 1, target_code, _] = feature.values.as_slice() else {
        return Vec::new();
    };
    let target = cast_target(managers, pool, determinism, owner_uid, *skill_id, *target_code);
    spent_ops(origin, owner_uid, buff_uid, *skill_id, target)
}

/// The channel's own target code only picks the cast's main target when the spell has a
/// group target of its own: 天使娜娜's 欢颂 (838#31000507#1#210#7) casts 天使的邀约 "on the
/// enemy with the lowest HP%", and officially that enemy is the step's target while the spell
/// hits every enemy (2332 round 2: 15605 on -2 and 28995 on -3).
fn keep_group_target(context: &mut super::registry::RuntimeContext<'_>, op: &mut RuleOp) {
    let RuleOp::Skill(invocation) = op else {
        return;
    };
    let SkillTarget::LogicRule(code) = invocation.target else {
        return;
    };
    invocation.target = cast_target(
        context.managers,
        context.pool,
        context.determinism,
        invocation.plan.source_uid,
        invocation.plan.skill_id,
        code,
    );
}

pub fn context_scoped_rule_ops(
    context: &mut super::registry::RuntimeContext<'_>,
) -> Option<Vec<super::BuffActRuleOp>> {
    let event = context.event?;
    let mut ops = rule_ops(context.managers, context.subscriber, event)?;
    if event.kind() == EventKind::RoundStart
        && let Some(cast) = ops.first_mut()
    {
        keep_group_target(context, cast);
    }
    Some(scope_ops(context.subscriber, event, ops))
}

/// The round-start cast frames like 731: the cast in the channel's own step, the removal
/// in a separate step of the same subscriber (8-19 official capture).
fn scope_ops(
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    ops: Vec<RuleOp>,
) -> Vec<super::BuffActRuleOp> {
    if event.kind() == EventKind::RoundStart {
        return ops
            .into_iter()
            .enumerate()
            .map(|(index, op)| match index {
                0 => super::BuffActRuleOp::subscriber(op),
                _ => super::BuffActRuleOp::separate_subscriber_from_owner(op),
            })
            .collect();
    }
    let Some(definition) =
        super::registry::find(subscriber.key.definition.opcode, &subscriber.act_type)
    else {
        return Vec::new();
    };
    super::scoped_rule_ops(
        definition.runtime.frame.frame_scope,
        definition.runtime.frame.frame_source,
        ops,
    )
}

#[cfg(test)]
mod tests;
