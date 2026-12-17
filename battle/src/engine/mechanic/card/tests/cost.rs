use super::*;

#[test]
fn sovereign_card_waives_ap_by_card_type() {
    let managers = BattleManagers::seeded(&Fight::default());
    let catalog = crate::engine::skill::effect::catalog::SkillEffectCatalog::default();
    let mut card = CardInfo {
        uid: Some(10),
        skill_id: Some(31472131),
        card_type: Some(sonettobuf::card_info::CardType::Skill3 as i32),
        ..Default::default()
    };

    assert!(!CardMechanic.uses_action_point(&card, 10, 31472131, &managers, &catalog));
    card.card_type = None;
    assert!(CardMechanic.uses_action_point(&card, 10, 31472131, &managers, &catalog));
}

#[test]
fn common_ultimate_uses_base_gauge_before_cost_offset() {
    crate::test_support::init_config();
    for (moxie, ready) in [(4, false), (5, true)] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3140),
                    current_hp: Some(100),
                    ex_point: Some(moxie),
                    ex_point_max: Some(6),
                    expoint_max_add: Some(-1),
                    ex_skill: Some(31402141),
                    buffs: [31400000, 31400010]
                        .into_iter()
                        .enumerate()
                        .map(|(index, buff_id)| BuffInfo {
                            uid: Some(index as i64 + 20),
                            buff_id: Some(buff_id),
                            from_uid: Some(10),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.ex_point.add_max(10, 2);
        let pool = TargetPool::from_fight(&fight);
        let unit = &pool.attacker_main[0];
        assert_eq!(managers.ex_point.maximum(10), Some(7));
        assert_eq!(CardMechanic.required_ultimate_cost(&managers, unit), 5);
        assert_eq!(
            !CardMechanic
                .special_team_cards(&pool, &managers, &[])
                .is_empty(),
            ready
        );
    }
}

#[test]
fn disabled_moxie_does_not_turn_an_existing_ultimate_into_a_free_card() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(80509212),
                current_hp: Some(100),
                ex_point_max: Some(0),
                ex_skill: Some(52720331),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let unit = &pool.attacker_main[0];
    assert_eq!(managers.ex_point.maximum(10), Some(0));
    assert_eq!(CardMechanic.required_ultimate_cost(&managers, unit), 5);
    assert!(!CardMechanic.ultimate_ready(&managers, unit));
}

#[test]
fn a_special_card_costs_an_action_point_only_by_its_type() {
    // Client FightCardDataHelper.playActCost: a side-owned card (uid 0 / -99999) other than a
    // universal card pays only as ROUGE_SP or USE_ACT_POINT. 11-5's 「寻找掩护」 (type 0) is free
    // (5 cards on 3 points, official 2026-12-15); 8-19's deck 【空弹壳】 (type 5) pays.
    let managers = BattleManagers::seeded(&Fight::default());
    let catalog = crate::engine::skill::effect::catalog::SkillEffectCatalog::default();
    let special = |owner, card_type: Option<sonettobuf::card_info::CardType>| CardInfo {
        uid: Some(owner),
        hero_id: Some(0),
        skill_id: Some(530000435),
        card_type: card_type.map(|card_type| card_type as i32),
        ..Default::default()
    };

    let free = special(0, None);
    assert!(!CardMechanic.uses_action_point(&free, 0, 530000435, &managers, &catalog));
    let enemy = special(-99_999, None);
    assert!(!CardMechanic.uses_action_point(&enemy, -99_999, 530000435, &managers, &catalog));
    for paying in [
        sonettobuf::card_info::CardType::CardDeckUseActPoint,
        sonettobuf::card_info::CardType::RougeSp,
    ] {
        let card = special(0, Some(paying));
        assert!(CardMechanic.uses_action_point(&card, 0, 530000435, &managers, &catalog));
    }
    let hero_card = CardInfo {
        uid: Some(10),
        skill_id: Some(31472131),
        ..Default::default()
    };
    assert_eq!(
        crate::engine::manager::card::special_card_uses_action_point(&hero_card),
        None
    );
}

#[test]
fn a_free_special_card_takes_no_normal_hand_slot_but_counts_toward_ten_cards() {
    let fight = Fight::default();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        hero_id: Some(if uid == 0 { 0 } else { 3001 }),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        ..Default::default()
    };
    // 11-5 野菊花 round 3 (official 2026-12-15): 7 normal cards and 3 「寻找掩护」 hold 10 cards.
    let mut hand = vec![card(0, 530000435); 3];
    hand.extend((0..7).map(|index| card(10 + index, 30800111)));
    managers
        .card
        .execute_command(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand,
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();

    assert!(!CardMechanic.counts_toward_hand_limit(&card(0, 530000435), &managers, &pool));
    assert_eq!(CardMechanic.refill_hand_len(&managers, &pool), 7);
    assert!(CardMechanic.special_cards_fill_hand(&managers, &pool));
}
