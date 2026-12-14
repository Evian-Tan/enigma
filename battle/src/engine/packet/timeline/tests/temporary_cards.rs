use super::*;

#[test]
fn temporary_card_projection_uses_the_committed_operation() {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60175, "DirectUseBigSkill"),
    };
    let mut cards = CardManager::default();
    let changes = cards
        .execute_command(CardCommand::AddTemporary(CardAddTemporary {
            origin,
            target_uid: 10,
            skill_id: 999,
            hero_id: None,
            reserve_id: 12,
            team_type: 1,
            kind: crate::engine::manager::card::TemporaryCardKind::ConfiguredSkill,
            cast_skill_id: 0,
        }))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].target_id, Some(10));
    assert_eq!(effects[0].effect_num, Some(999));
    assert_eq!(effects[0].reserve_id, Some(12));
    assert_eq!(effects[0].team_type, Some(1));
    assert_eq!(
        effects[1].effect_type,
        Some(EffectType::Changetotempcard as i32)
    );
}

#[test]
fn temporary_expiration_projects_the_removed_hand_positions() {
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TemporaryCardExpiration"),
    };
    let mut cards = CardManager::new(vec![
        sonettobuf::CardInfo {
            uid: Some(10),
            skill_id: Some(100),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(10),
            skill_id: Some(200),
            ..Default::default()
        },
    ]);
    cards
        .execute_command(CardCommand::MarkTemporary(
            crate::engine::manager::card::CardMarkTemporary {
                origin,
                indices: vec![1],
                team_type: 1,
                config_effect: 50023,
            },
        ))
        .unwrap();
    let changes = cards
        .execute_command(CardCommand::ExpireTemporary { origin })
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Cardremove as i32));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("2"));
    assert_eq!(
        effects[0].json_param.as_deref(),
        Some(r#"{"buffActActiveIds":""}"#)
    );
}

#[test]
fn card_setup_is_state_only() {
    let mut cards = CardManager::default();
    let changes = cards
        .execute_command(CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: Vec::new(),
                draw_pile: Vec::new(),
                deck_num: 16,
            },
        ))
        .unwrap();

    assert!(
        project_change_for_test(&BattleChange::Card(Box::new(changes)))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_precast_card_from_the_side_is_written_as_addsphandcard() {
    // 30010702 (60300#31446062), capture of 2026-12-13 01:32: Addsphandcard naming
    // the card, with the behavior as configEffect and the cast skill as effectNum1.
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60300, "AddSpTempCard2"),
    };
    let mut cards = CardManager::default();
    let changes = cards
        .execute_command(CardCommand::AddTemporary(CardAddTemporary {
            origin,
            target_uid: 0,
            skill_id: 31_446_062,
            hero_id: None,
            reserve_id: 0,
            team_type: 1,
            kind: crate::engine::manager::card::TemporaryCardKind::PrecastSkill,
            cast_skill_id: 30_010_702,
        }))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Addsphandcard as i32));
    assert_eq!(effects[0].target_id, Some(0));
    assert_eq!(effects[0].effect_num, Some(31_446_062));
    assert_eq!(effects[0].effect_num1, Some(30_010_702));
    assert_eq!(effects[0].config_effect, Some(60300));
    assert_eq!(
        effects[0].card_info.as_ref().and_then(|card| card.temp_card),
        Some(true)
    );
}
