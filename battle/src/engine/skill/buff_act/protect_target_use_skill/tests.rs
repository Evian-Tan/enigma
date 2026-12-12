use super::*;
use crate::engine::skill::action::ActionEvent;
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

/// 梁月 (uid 1) with 除厄·壹 (31100121, casting 31100111) on an ally (uid 2), and two enemies.
fn fight(duration: i32) -> Fight {
    let entity = |uid: i64, team: i32, hp: i32, buffs: Vec<BuffInfo>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(hp),
        buffs,
        ..Default::default()
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(1, 1, 100, Vec::new()),
                entity(
                    2,
                    1,
                    100,
                    vec![BuffInfo {
                        uid: Some(900),
                        buff_id: Some(31_100_121),
                        from_uid: Some(1),
                        duration: Some(duration),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 80, Vec::new()), entity(-2, 2, 30, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn ops_for(fight: &Fight, kind: EventKind, event: &BattleEvent) -> Vec<RuleOp> {
    let managers = BattleManagers::seeded(fight);
    let pool = TargetPool::from_fight(fight);
    let subscriber = crate::engine::skill::subscriber::for_active_buffs(&managers, kind)
        .into_iter()
        .find(|subscriber| subscriber.key.definition.opcode == 899)
        .unwrap_or_else(|| panic!("除厄 must subscribe to {kind:?}"));
    rule_ops(&managers, &pool, &subscriber, event).expect("除厄 resolves")
}

fn cast_target(ops: &[RuleOp]) -> Option<(i64, i32, i64)> {
    ops.iter().find_map(|op| match op {
        RuleOp::Skill(cast) => match cast.target {
            SkillTarget::Explicit(target) => Some((cast.plan.source_uid, cast.plan.skill_id, target)),
            _ => None,
        },
        _ => None,
    })
}

#[test]
fn round_end_strikes_the_weakest_enemy_and_spends_the_last_round() {
    crate::test_support::init_config();
    let ops = ops_for(
        &fight(1),
        EventKind::RoundEnd,
        &BattleEvent::Kind(EventKind::RoundEnd),
    );
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -2)));
    assert!(ops.iter().any(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(remove)))
            if remove.target_uid == 2 && remove.selector == BuffRemoveSelector::Uid(900)
    )));
}

#[test]
fn a_longer_buff_loses_one_round_per_cast() {
    crate::test_support::init_config();
    let ops = ops_for(
        &fight(2),
        EventKind::RoundEnd,
        &BattleEvent::Kind(EventKind::RoundEnd),
    );
    assert!(ops.iter().any(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::ChangeDuration(change)))
            if change.target_uid == 2 && change.delta == -1
    )));
}

#[test]
fn the_holders_played_attack_is_followed_at_its_target() {
    crate::test_support::init_config();
    let attack = ActionEvent {
        source_uid: 2,
        target_uid: -1,
        attack_target_uid: Some(-1),
        is_attack: true,
        card_index: 1,
        mode: SkillExecutionMode::Active,
        ..Default::default()
    };
    let ops = ops_for(&fight(1), EventKind::AllyAction, &BattleEvent::AllyAction(attack.clone()));
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -1)));

    // A triggered cast (no active card) does not chain into another follow-up.
    let triggered = ActionEvent {
        mode: SkillExecutionMode::default(),
        card_index: 0,
        ..attack
    };
    let ops = ops_for(&fight(1), EventKind::AllyAction, &BattleEvent::AllyAction(triggered));
    assert!(ops.is_empty());
}
