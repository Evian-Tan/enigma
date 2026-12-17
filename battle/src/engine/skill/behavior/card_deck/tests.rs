use sonettobuf::{CardInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        card::{CardChangeKind, CardManager, CardSetup},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::classify::BehaviorSpec,
        target::{TargetContext, TargetPool},
    },
};

fn behavior(args: &[i32]) -> ParsedBehavior {
    ParsedBehavior::from_spec(
        BehaviorSpec::new(60096, "CardDeckGenerate"),
        args.to_vec(),
        args.iter().map(i32::to_string).collect(),
    )
}

#[test]
fn only_the_evidenced_unowned_action_point_form_is_supported() {
    assert!(supports_arguments(&behavior(&[222101, 0, 12, 1, 0])));
    assert!(supports_arguments(&behavior(&[222101, 0, 2, 1, 0])));
    for args in [
        [222101, 1, 2, 1, 0],
        [222101, 0, 2, 0, 0],
        [222101, 0, 2, 1, 1],
        [222101, 0, 0, 1, 0],
        [0, 0, 2, 1, 0],
    ] {
        assert!(!supports_arguments(&behavior(&args)), "{args:?}");
    }
}

fn fight() -> Fight {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn emit(target_uid: i64, args: &[i32]) -> Option<Vec<RuleOp>> {
    let fight = fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    Handler::emit_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid,
            active_skill_id: 222001541,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior(args),
    )
}

#[test]
fn enemy_puts_unowned_action_point_cards_into_the_players_deck() {
    let ops = emit(10, &[222101, 0, 12, 1, 0]).unwrap();

    let [RuleOp::Command(BattleCommand::Card(CardCommand::GenerateDeck(generate)))] =
        ops.as_slice()
    else {
        panic!("expected one deck generation, got {ops:?}");
    };
    assert_eq!(generate.team_type, 1);
    assert_eq!(generate.cards.len(), 12);
    assert!(generate.cards.iter().all(|card| card.uid == Some(0)
        && card.hero_id == Some(0)
        && card.skill_id == Some(222101)
        && card.temp_card == Some(false)
        && card.card_type == Some(CardType::CardDeckUseActPoint as i32)));
}

#[test]
fn a_deck_on_the_enemy_side_is_not_modelled() {
    assert!(emit(-1, &[222101, 0, 2, 1, 0]).is_none());
}

#[test]
fn generated_cards_raise_the_deck_count_and_leave_the_deck_once_drawn() {
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let shell = || {
        let mut shell = card(0, 222101);
        shell.card_type = Some(CardType::CardDeckUseActPoint as i32);
        shell
    };
    let mut manager = CardManager::default();
    manager
        .execute_command(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![card(10, 100)],
            deck_num: 16,
        }))
        .unwrap();

    let changes = manager
        .execute_command(CardCommand::GenerateDeck(CardGenerateDeck {
            origin: super::super::command_origin(&behavior(&[222101, 0, 2, 1, 0])).unwrap(),
            cards: vec![shell(), shell()],
            team_type: 1,
        }))
        .unwrap();

    assert_eq!(changes.kind, CardChangeKind::DeckGenerated);
    assert_eq!(manager.deck_num(), 18);
    assert_eq!(manager.draw_pile().len(), 3);
    assert!(manager.consume_draw_card(&shell()));
    assert!(manager.consume_draw_card(&card(10, 100)));
    assert!(manager.consume_draw_card(&shell()));
    assert!(manager.draw_pile().is_empty());
    // Only the hero's card went to the discard pile: a recycle brings it back
    // and leaves the shells out.
    assert_eq!(manager.recycle_draw_pile(), Some(16));
    assert_eq!(manager.draw_pile().len(), 1);
    assert_eq!(manager.draw_pile()[0].skill_id, Some(100));
}

#[test]
fn deck_generation_only_targets_the_players_side() {
    let mut manager = CardManager::default();
    assert!(
        manager
            .execute_command(CardCommand::GenerateDeck(CardGenerateDeck {
                origin: super::super::command_origin(&behavior(&[222101, 0, 2, 1, 0])).unwrap(),
                cards: vec![CardInfo {
                    uid: Some(0),
                    skill_id: Some(222101),
                    ..Default::default()
                }],
                team_type: 2,
            }))
            .is_err()
    );
}
