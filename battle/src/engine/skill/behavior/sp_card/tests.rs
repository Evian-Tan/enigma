use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        card::{CardChange, CardChangeKind, CardManager},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::classify::BehaviorSpec,
        target::{TargetContext, TargetPool},
    },
};

const FIND_COVER: i32 = 530000435;

fn behavior(args: &[i32]) -> ParsedBehavior {
    ParsedBehavior::from_spec(
        BehaviorSpec::new(60006, "AddSpCard"),
        args.to_vec(),
        args.iter().map(i32::to_string).collect(),
    )
}

#[test]
fn only_the_single_card_form_is_supported() {
    assert!(supports_arguments(&behavior(&[FIND_COVER])));
    assert!(!supports_arguments(&behavior(&[0])));
    assert!(!supports_arguments(&behavior(&[FIND_COVER, 1])));
}

fn emit(target_uid: i64) -> Vec<RuleOp> {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    Handler::emit_ops(
        BehaviorOpContext {
            source_uid: target_uid,
            source_team: 0,
            target_uid,
            active_skill_id: 530000436,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior(&[FIND_COVER]),
    )
    .unwrap()
}

fn add(target_uid: i64) -> CardAddSpCard {
    let ops = emit(target_uid);
    let [RuleOp::Command(BattleCommand::Card(CardCommand::AddSpCard(add)))] = ops.as_slice()
    else {
        panic!("expected one special card, got {ops:?}");
    };
    *add
}

#[test]
fn each_side_rule_announces_the_card_on_its_own_side() {
    // 11-5 野菊花 (official 2026-12-15): 530000436 from side 0 (team 1), 530000433 from -99999.
    let player = add(ATTACKER_SIDE_UID);
    assert_eq!((player.target_uid, player.team_type, player.skill_id), (0, 1, FIND_COVER));
    let enemy = add(DEFENDER_SIDE_UID);
    assert_eq!((enemy.target_uid, enemy.team_type), (DEFENDER_SIDE_UID, 2));
}

#[test]
fn only_the_players_side_gets_the_card_in_hand() {
    let mut manager = CardManager::default();

    let changes = manager
        .execute_command(CardCommand::AddSpCard(add(ATTACKER_SIDE_UID)))
        .unwrap();
    assert_eq!(changes.kind, CardChangeKind::SpCardAdded);
    assert_eq!(
        changes.operation,
        Some(CardChange::SpCardAdd {
            target_uid: 0,
            skill_id: FIND_COVER,
            reserve_id: 0,
            team_type: 1,
        })
    );
    let [card] = manager.hand() else {
        panic!("expected the card in hand, got {:?}", manager.hand());
    };
    assert_eq!(
        (card.uid, card.hero_id, card.skill_id, card.temp_card),
        (Some(0), Some(0), Some(FIND_COVER), Some(false))
    );

    let changes = manager
        .execute_command(CardCommand::AddSpCard(add(DEFENDER_SIDE_UID)))
        .unwrap();
    assert!(changes.added.is_none());
    assert_eq!(manager.hand().len(), 1);
}

#[test]
fn the_opening_card_joins_the_opening_hand() {
    // Officially the first 「寻找掩护」 already sits in the opening CardInfoPush, after the dealt
    // cards (11-5, 2026-12-15 capture: 7 hero cards, then 530000435).
    let mut manager = CardManager::default();
    manager.begin_opening_deal(crate::engine::fight::versions::FightVersion::V7);

    manager
        .execute_command(CardCommand::AddSpCard(add(ATTACKER_SIDE_UID)))
        .unwrap();

    let opening = manager.opening_deal().expect("the opening deal is recorded");
    assert_eq!(opening.last().and_then(|card| card.skill_id), Some(FIND_COVER));
}
