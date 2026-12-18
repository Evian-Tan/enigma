use super::*;
use crate::engine::skill::action::{ActionEvent, SkillExecutionMode};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

/// 梁月 (uid 1) with 除厄·壹 (31100121, casting 31100111) on an ally (uid 2), and two enemies.
fn fight(duration: i32) -> Fight {
    fight_with_enemies(duration, 80, 30)
}

fn fight_with_enemies(duration: i32, first_hp: i32, second_hp: i32) -> Fight {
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
            entitys: vec![
                entity(-1, 2, first_hp, Vec::new()),
                entity(-2, 2, second_hp, Vec::new()),
            ],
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

fn round_end() -> BattleEvent {
    BattleEvent::BuffsSettled(Vec::new())
}

#[test]
fn round_end_strikes_the_weakest_enemy_and_spends_the_last_round() {
    crate::test_support::init_config();
    let ops = ops_for(&fight(1), EventKind::RoundEndFinalSettlement, &round_end());
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -2)));
    assert!(ops.iter().any(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveDetonated(remove)))
            if remove.target_uid == 2 && remove.selector == BuffRemoveSelector::Uid(900)
    )));
}

#[test]
fn a_longer_buff_loses_one_round_per_cast() {
    crate::test_support::init_config();
    let ops = ops_for(&fight(2), EventKind::RoundEndFinalSettlement, &round_end());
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

    // An extra action of the holder's is an attack too (梁月's 八灵震慴 sets off her own
    // 除厄 in the official capture of 2026-12-12).
    let extra = ActionEvent {
        card_index: 0,
        extra_skill_kind: ExtraSkillKind::ExtraAction.id(),
        ..attack.clone()
    };
    let ops = ops_for(&fight(1), EventKind::AllyAction, &BattleEvent::AllyAction(extra));
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -1)));

    // A cast made by 除厄 does not chain into another one.
    let own = ActionEvent {
        card_index: 0,
        extra_skill_kind: ExtraSkillKind::ExtraAction.id(),
        trigger: SkillTrigger::ProtectTarget,
        ..attack
    };
    let ops = ops_for(&fight(1), EventKind::AllyAction, &BattleEvent::AllyAction(own));
    assert!(ops.is_empty());
}

#[test]
fn the_cast_is_an_extra_action_marked_as_protect_target() {
    crate::test_support::init_config();
    let ops = ops_for(&fight(1), EventKind::RoundEndFinalSettlement, &round_end());
    let cast = ops
        .iter()
        .find_map(|op| match op {
            RuleOp::Skill(cast) => Some(cast),
            _ => None,
        })
        .expect("除厄 casts");
    assert_eq!(cast.extra_skill_kind, Some(ExtraSkillKind::ExtraAction));
    assert_eq!(cast.trigger, SkillTrigger::ProtectTarget);
}

#[test]
fn the_end_of_the_players_turn_is_not_the_round_end() {
    crate::test_support::init_config();
    // Officially 除厄 waits for the end of the whole round, after the enemies act.
    let managers = BattleManagers::seeded(&fight(1));
    assert!(
        crate::engine::skill::subscriber::for_active_buffs(&managers, EventKind::RoundEnd)
            .into_iter()
            .all(|subscriber| subscriber.key.definition.opcode != 899)
    );
}

#[test]
fn a_target_killed_by_the_attack_hands_the_cast_to_a_living_enemy() {
    crate::test_support::init_config();
    // 洛伦兹蝴蝶's finisher killed -1 in the official capture; 除厄 struck -2 instead.
    let attack = ActionEvent {
        source_uid: 2,
        target_uid: -1,
        attack_target_uid: Some(-1),
        is_attack: true,
        card_index: 1,
        mode: SkillExecutionMode::Active,
        ..Default::default()
    };
    let ops = ops_for(
        &fight_with_enemies(1, 0, 30),
        EventKind::AllyAction,
        &BattleEvent::AllyAction(attack),
    );
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -2)));
}

#[test]
fn nothing_happens_when_no_enemy_is_left() {
    crate::test_support::init_config();
    // An empty answer, not a failure: a failed buff act would end the player's session.
    let ops = ops_for(
        &fight_with_enemies(1, 0, 0),
        EventKind::RoundEndFinalSettlement,
        &round_end(),
    );
    assert!(ops.is_empty());
}

/// An enemy action against the holder (uid 2) at `phase`.
fn enemy_attack(phase: crate::engine::skill::action::SkillPhase) -> BattleEvent {
    BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 0,
        skill_id: 109_380_001,
        target_uid: 2,
        target_uids: vec![1, 2],
        attacked_target_uids: vec![1, 2],
        phase,
        skill_slot: 1,
        is_attack: true,
        rank: 0,
        skill_type: 0,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 100,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        played_card_extra: false,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
        red_or_blue_spend: Default::default(),
    })
}

#[test]
fn an_enemy_attack_is_answered_once_when_its_action_closes() {
    use crate::engine::{event::subscription::ReactionTiming, skill::action::SkillPhase};

    crate::test_support::init_config();
    // Official captures of 2026-12-12..14 (20 samples): being attacked is read once per enemy
    // action, and the cast comes after that action's other reactions.
    let ops = ops_for(&fight(1), EventKind::SkillAction, &enemy_attack(SkillPhase::HitPassives));
    assert_eq!(cast_target(&ops), Some((1, 31_100_111, -1)));
    for phase in [
        SkillPhase::Immediate,
        SkillPhase::Damage,
        SkillPhase::AfterDamage,
        SkillPhase::AfterHit,
    ] {
        assert!(
            ops_for(&fight(1), EventKind::SkillAction, &enemy_attack(phase)).is_empty(),
            "{phase:?}"
        );
    }
    let definition = super::super::registry::find(899, "ProtectTargetUseSkill").unwrap();
    assert_eq!(
        definition.runtime.schedule.timing_for(
            BattleManagers::seeded(&fight(1)).catalog(),
            31_100_121,
            &[31_100_111],
            EventKind::SkillAction,
        ),
        ReactionTiming::AfterAction
    );
    assert!(!definition.runtime.subscription.events.contains(&EventKind::BeAttacked));
}
