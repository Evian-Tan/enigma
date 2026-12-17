use super::*;
use sonettobuf::FightTeam;

#[test]
fn blocked_ultimate_falls_back_to_the_first_normal_skill() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(10),
                ex_skill: Some(103),
                skill_group1: vec![101],
                skill_group2: vec![102],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    assert_eq!(
        player_candidate_pool(crate::test_support::game_data(), &fight, |_| true)
            .into_iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![103, 102]
    );
    assert_eq!(
        player_candidate_pool(crate::test_support::game_data(), &fight, |_| false)
            .into_iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![101, 102]
    );
}

#[test]
fn normal_cards_do_not_infer_temporary_status_from_owner_uid() {
    let card = card_for(
        &FightEntityInfo {
            uid: Some(-1),
            skill_group1: vec![101],
            ..Default::default()
        },
        Some(101),
    )
    .unwrap();

    assert_eq!(card.temp_card, Some(false));
}

#[test]
fn device_draw_bag_uses_each_owners_selected_device() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3144),
                    ex_skill_level: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3025),
                    ex_skill_level: Some(3),
                    destiny_stone: Some(302502),
                    destiny_rank: Some(4),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let cards = device_draw_bag(crate::test_support::game_data(), &fight);
    let count = |uid, hero_id, skill_id| {
        cards
            .iter()
            .filter(|card| {
                card.uid == Some(uid)
                    && card.hero_id == Some(hero_id)
                    && card.skill_id == Some(skill_id)
            })
            .count()
    };

    assert_eq!(cards.len(), 10);
    assert_eq!(count(10, 3144, 31446011), 2);
    assert_eq!(count(10, 3144, 31446012), 2);
    assert_eq!(count(10, 3144, 31447001), 1);
    assert_eq!(count(11, 3025, 31446021), 3);
    assert_eq!(count(11, 3025, 31446022), 1);
    assert_eq!(count(11, 3025, 31447002), 1);
}

fn supporter_fight() -> Fight {
    let hero = |uid, position, group1: i32, group2: i32| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(100),
        skill_group1: vec![group1],
        skill_group2: vec![group2],
        ..Default::default()
    };
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![hero(20, 2, 201, 202), hero(10, 1, 101, 102)],
            sp_entitys: vec![
                // 8-19's spSupporter: a monster on the player's side with cards.
                FightEntityInfo {
                    uid: Some(-2),
                    position: Some(5),
                    current_hp: Some(100),
                    skill_group1: vec![222001811],
                    skill_group2: vec![222001821],
                    ex_skill: Some(222001831),
                    ..Default::default()
                },
                // A passive-only special unit plays no cards.
                FightEntityInfo {
                    uid: Some(-3),
                    position: Some(6),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn card_playing_special_supporters_follow_the_heroes_as_card_owners() {
    let fight = supporter_fight();

    assert_eq!(card_owner_uids(&fight), vec![10, 20, -2]);
    assert_eq!(active_player_uids(&fight), vec![10, 20]);
    assert_eq!(
        normal_player_candidate_pool_with(&fight, |_| false)
            .into_iter()
            .map(|card| (card.uid.unwrap_or_default(), card.skill_id.unwrap_or_default()))
            .collect::<Vec<_>>(),
        vec![
            (10, 101),
            (20, 201),
            (-2, 222001811),
            (10, 102),
            (20, 202),
            (-2, 222001821),
        ]
    );
}

#[test]
fn a_fallen_supporter_owns_no_cards() {
    let mut fight = supporter_fight();
    fight.attacker.as_mut().unwrap().sp_entitys[0].current_hp = Some(0);

    assert_eq!(card_owner_uids(&fight), vec![10, 20]);
}
