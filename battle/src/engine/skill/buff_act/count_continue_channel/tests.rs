use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::rule::DefinitionKey,
};

fn subscriber() -> BuffActSubscriber {
    BuffActSubscriber {
        owner_uid: -1,
        source_uid: -1,
        buff_uid: 21,
        buff_id: 31000441,
        team_type: 2,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::RoundStart,
            DefinitionKey::new(838, "CountContinueChannel"),
        ),
        act_type: "CountContinueChannel".to_owned(),
        effect_time: 1041,
        effect_condition: 0,
        args: vec![31000505, 1, 210, 7],
        raw: "838#31000505#1#210#7".to_owned(),
    }
}

fn managers_with_count(ex_info: i32) -> BattleManagers {
    BattleManagers::seeded(&sonettobuf::Fight {
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(21),
                    buff_id: Some(31000441),
                    ex_info: Some(ex_info),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    })
}

#[test]
fn round_end_counts_the_channel_down_by_its_step() {
    let round_end = BattleEvent::Kind(EventKind::RoundEndAfterFinalSettlement);

    let ops = rule_ops(&managers_with_count(7), &subscriber(), &round_end).unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(BuffSetState {
            target_uid: -1,
            buff_uid: 21,
            ex_info: Some(6),
            ..
        })))]
    ));
}

#[test]
fn round_end_leaves_a_finished_count_alone() {
    let round_end = BattleEvent::Kind(EventKind::RoundEndAfterFinalSettlement);

    assert_eq!(
        rule_ops(&managers_with_count(0), &subscriber(), &round_end),
        Some(Vec::new())
    );
}

#[test]
fn a_fallen_casters_channel_does_not_count_down() {
    let round_end = BattleEvent::Kind(EventKind::RoundEndAfterFinalSettlement);
    let mut fallen = subscriber();
    fallen.owner_alive = false;

    assert_eq!(
        rule_ops(&managers_with_count(1), &fallen, &round_end),
        Some(Vec::new())
    );
}

#[test]
fn round_start_casts_a_finished_count_then_removes_the_channel() {
    let round_start = BattleEvent::RoundStart;

    let ops = rule_ops(&managers_with_count(0), &subscriber(), &round_start).unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Skill(SkillInvocation {
                plan: SkillRequest {
                    skill_id: 31000505,
                    ..
                },
                target: SkillTarget::LogicRule(210),
                ..
            }),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::Uid(21),
                ..
            })))
        ]
    ));
}

#[test]
fn round_start_leaves_a_running_count_alone() {
    let round_start = BattleEvent::RoundStart;

    assert_eq!(
        rule_ops(&managers_with_count(2), &subscriber(), &round_start),
        Some(Vec::new())
    );
}

#[test]
fn a_spent_channel_aims_a_group_spell_at_its_pick_and_keeps_the_group() {
    // 欢颂 casts 天使的邀约 (logic target 202) "on the enemy with the lowest HP%" (210):
    // officially that enemy is only the main target and every enemy is hit (2332 round 2).
    crate::test_support::init_config();
    let enemy = |uid, hp| sonettobuf::FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![enemy(-1, 90), enemy(-2, 30)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight).runtime_view(&managers);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();

    assert_eq!(
        cast_target(&managers, &pool, &mut determinism, 10, 31000507, 210),
        SkillTarget::Explicit(-2)
    );
    // A single-target spell keeps the channel's rule as its target.
    assert_eq!(
        cast_target(&managers, &pool, &mut determinism, 10, 31000457, 210),
        SkillTarget::LogicRule(210)
    );
}

#[test]
fn a_count_spent_by_a_reduction_casts_at_once_and_leaves() {
    // 0016 round 2: 餍足的一餐's 60094 took 欢颂 to 0 and 天使的邀约 followed in that step,
    // then the channel left with configEffect 0.
    crate::test_support::init_config();
    let managers = managers_with_count(0);
    let fight = sonettobuf::Fight::default();
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight).runtime_view(&managers);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: DefinitionKey::new(60094, "ReduceCastChannelCount"),
    };

    let ops = spent_by_reduction_ops(&managers, &pool, &mut determinism, -1, 21, origin);

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Skill(SkillInvocation {
                plan: SkillRequest {
                    skill_id: 31000505,
                    source_uid: -1,
                },
                ..
            }),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(21),
                origin: crate::engine::skill::rule::CommandOrigin {
                    key: DefinitionKey { opcode: 0, .. },
                    ..
                },
            })))
        ]
    ));
}
