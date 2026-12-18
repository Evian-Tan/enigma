use super::*;

#[test]
fn extending_rules_preserves_configured_order_and_deduplicates() {
    let mut manager = BattleRuleManager::default();
    manager.extend_owned_skills([
        OwnedBattleSkill {
            owner_uid: 0,
            skill_id: 20,
        },
        OwnedBattleSkill {
            owner_uid: 0,
            skill_id: 10,
        },
        OwnedBattleSkill {
            owner_uid: 0,
            skill_id: 20,
        },
    ]);

    assert_eq!(
        manager.owned_skills().collect::<Vec<_>>(),
        vec![(0, 20), (0, 10)]
    );
}

#[test]
fn max_round_increase_uses_the_battle_base_and_configured_cap() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let fight = Fight {
        battle_id: Some(1_211),
        ..Default::default()
    };
    let mut manager = BattleRuleManager::seed(catalog, &fight);

    let marker = manager
        .add_max_round(MaxRoundCommand {
            increment: 1,
            cap: 30,
        })
        .unwrap();
    assert_eq!(manager.max_round(), Some(21));
    assert_eq!(marker.effect_num, 1);
    assert_eq!(marker.config_effect, 0);

    manager.add_max_round(MaxRoundCommand {
        increment: 20,
        cap: 30,
    });
    assert_eq!(manager.max_round(), Some(30));
}

#[test]
fn player_reserves_are_immediate_and_monsters_require_the_rule() {
    let mut manager = BattleRuleManager::default();

    assert!(manager.promotes_reserves_immediately(1));
    assert!(!manager.promotes_reserves_immediately(2));

    manager.enable_immediate_reserve_promotion(ImmediateReservePromotionCommand { team_type: 2 });
    assert!(manager.promotes_reserves_immediately(2));
}

#[test]
fn weight_skill_rolls_show_at_once_and_wait_for_their_sides_power_clear() {
    // 9-11 骰子游戏: SKILLWEIGHTSELECT at the roll, the cast after the side's power clear.
    let mut manager = BattleRuleManager::default();
    let marker = manager.select_weight_skill(WeightSkillSelectCommand {
        source_uid: 0,
        team: 1,
        skill_id: 426000956,
    });
    assert_eq!(
        (marker.target_uid, marker.effect_type, marker.effect_num),
        (
            0,
            sonettobuf::effect_type_enum::EffectType::Skillweightselect as i32,
            426000956
        )
    );
    assert!(manager.take_weight_skills(2).is_empty());
    assert_eq!(
        manager.take_weight_skills(1),
        vec![WeightSkillSelectCommand {
            source_uid: 0,
            team: 1,
            skill_id: 426000956,
        }]
    );
    assert!(manager.take_weight_skills(1).is_empty());
    manager.extend_owned_skills([OwnedBattleSkill {
        owner_uid: 0,
        skill_id: 426000956,
    }]);
    manager.remove_owned_skill(0, 426000956);
    assert!(!manager.owns_skill(0, 426000956));
}
