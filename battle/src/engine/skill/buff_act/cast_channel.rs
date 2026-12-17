use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn rule_ops(subscriber: &BuffActSubscriber, event: &BattleEvent) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::CastChannel)
        || event.kind() != EventKind::RoundStart
    {
        return None;
    }
    let [skill_id, _, target_code, _] = subscriber.args.as_slice() else {
        return None;
    };
    let origin = super::command_origin(subscriber)?;
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *skill_id,
    });
    // Code 1 leaves the cast to the skill's own targeting: 13-7 吟诵 117373085 "731#117373086#1#1#1"
    // releases the all-enemy 117373086 on our four heroes in official 1651 R6/R9 (隐蔽刺杀 and
    // 依恋成长 pair code 1 with lowest-HP and all-enemy skills too).
    invocation.target = if *target_code == 1 {
        SkillTarget::Configured
    } else {
        SkillTarget::LogicRule(*target_code)
    };
    Some(vec![
        RuleOp::Skill(invocation),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin,
            target_uid: subscriber.owner_uid,
            selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
        }))),
    ])
}

/// The channel's last argument is the round start it ends on. 13-21 学习行为 117371041
/// (`731#117371021#1#1#2`) is granted during a round start and casts 词的意象 at the next one
/// (official 0515: granted R3 → cast R4, granted R5 → cast R6), not at the round start that
/// granted it; every other 731 row ends at the first round start (8-18 三点连发, 13-7 吟诵).
fn waits_for_a_later_round_start(
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    managers: &crate::engine::manager::BattleManagers,
) -> bool {
    event.kind() == EventKind::RoundStart
        && matches!(subscriber.args.as_slice(), [_, _, _, ends_on] if *ends_on > 1)
        && managers.buff.granted_in_this_round_start(subscriber.buff_uid)
}

pub fn scoped_rule_ops(
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    managers: &crate::engine::manager::BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
) -> Option<Vec<super::BuffActRuleOp>> {
    if super::subscriber_is_kind(subscriber, BuffActKind::CastChannel)
        && waits_for_a_later_round_start(subscriber, event, managers)
    {
        return Some(Vec::new());
    }
    rule_ops(subscriber, event).map(|mut ops| {
        aim_selected_target_cast(&mut ops, managers, pool);
        ops.into_iter()
            .enumerate()
            .map(|(index, op)| match index {
                0 => super::BuffActRuleOp::subscriber(op),
                _ => super::BuffActRuleOp::separate_subscriber_from_owner(op),
            })
            .collect()
    })
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [skill_id, _, target_code, _] if *skill_id > 0 && *target_code > 0)
}

/// A code-1 cast of a spell aimed at "the selected target" (its own logic target 1) has no
/// selection at round start and strikes the first enemy, as an attack's selected-target rule
/// falls back: 8-18 三点连发 `731#222001451#1#1#1` fired 托勒密-吟诵攻击 at 维拉 (position 1) in
/// official 0540 R4 and R7.
fn aim_selected_target_cast(
    ops: &mut [RuleOp],
    managers: &crate::engine::manager::BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
) {
    let Some(RuleOp::Skill(invocation)) = ops.first_mut() else {
        return;
    };
    if invocation.target != SkillTarget::Configured
        || managers.catalog().skill_logic_target(invocation.plan.skill_id)
            != Some(crate::engine::skill::target::request::SELECTED_TARGET_CODE)
    {
        return;
    }
    if let Some(first) = pool.field_enemies(invocation.plan.source_uid).first() {
        invocation.target = SkillTarget::Explicit(first.uid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{event::subscription::SubscriptionKey, skill::rule::DefinitionKey};

    #[test]
    fn round_start_casts_then_removes_the_channel() {
        let subscriber = BuffActSubscriber {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 20,
            buff_id: 30,
            team_type: 2,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundStart,
                DefinitionKey::new(731, "CastChannel"),
            ),
            act_type: "CastChannel".to_owned(),
            effect_time: 1041,
            effect_condition: 0,
            args: vec![40, 1, 210, 1],
            raw: "731#40#1#210#1".to_owned(),
        };

        assert!(matches!(
            rule_ops(&subscriber, &BattleEvent::RoundStart).as_deref(),
            Some([
                RuleOp::Skill(SkillInvocation {
                    plan: SkillRequest {
                        source_uid: 10,
                        skill_id: 40,
                    },
                    target: SkillTarget::LogicRule(210),
                    ..
                }),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    target_uid: 10,
                    selector: BuffRemoveSelector::Uid(20),
                    ..
                })))
            ])
        ));

        let configured = BuffActSubscriber {
            args: vec![117373086, 1, 1, 1],
            raw: "731#117373086#1#1#1".to_owned(),
            ..subscriber
        };
        assert!(matches!(
            rule_ops(&configured, &BattleEvent::RoundStart).as_deref(),
            Some([
                RuleOp::Skill(SkillInvocation {
                    target: SkillTarget::Configured,
                    ..
                }),
                _
            ])
        ));
    }
}
