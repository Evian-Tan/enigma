use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn reads_the_configured_action_point_bonus() {
    let feature = ActiveBuffFeature {
        owner_uid: 1,
        source_uid: 1,
        buff_uid: 1,
        buff_id: 1,
        amount: 2,
        team_type: 1,
        owner_alive: true,
        act_type: "BuffAddAct".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "709#1".to_owned(),
        values: vec![709, 1],
    };

    assert_eq!(contribution(&feature), Some((BuffActKind::BuffAddAct, 2)));

    let limit = ActiveBuffFeature {
        act_type: "BuffAddActLimit".to_owned(),
        raw: "920#1".to_owned(),
        values: vec![920, 1],
        ..feature.clone()
    };
    assert_eq!(
        contribution(&limit),
        Some((BuffActKind::BuffAddActLimit, 2))
    );

    let dead = ActiveBuffFeature {
        owner_alive: false,
        ..feature
    };
    assert_eq!(contribution(&dead), None);
}

#[test]
fn team_bonus_counts_equivalent_limited_buffs_once() {
    crate::test_support::init_config();
    let unit = |uid: i64, team_type, buffs: &[i32]| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        buffs: buffs
            .iter()
            .enumerate()
            .map(|(index, buff_id)| BuffInfo {
                uid: Some(uid.abs() * 100 + index as i64),
                buff_id: Some(*buff_id),
                from_uid: Some(uid),
                duration: Some(1),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                unit(1, 1, &[31370138, 30530303, 2137001]),
                unit(2, 1, &[31050121, 306600021, 2137001]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-3, 2, &[31050121])],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert_eq!(team_bonus(&managers, 1), 3);
    assert_eq!(team_bonus(&managers, 2), 1);
}

#[test]
fn a_skill_less_enemy_carries_no_action_point_change() {
    crate::test_support::init_config();
    let unit = |uid: i64, skills: Vec<i32>, buffs: &[i32]| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        skill_group1: skills,
        buffs: buffs
            .iter()
            .enumerate()
            .map(|(index, buff_id)| BuffInfo {
                uid: Some(uid.abs() * 100 + index as i64),
                buff_id: Some(*buff_id),
                from_uid: Some(uid),
                duration: Some(1),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    // 24251 is "709#-1": the skill-less part's reduction cancels nothing, the arm's still counts.
    let managers = BattleManagers::seeded(&Fight {
        defender: Some(FightTeam {
            entitys: vec![
                unit(-2, Vec::new(), &[24251]),
                unit(-4, vec![40840711], &[]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(team_bonus(&managers, 2), -1);
    assert_eq!(acting_team_bonus(&managers, 2), 0);

    let managers = BattleManagers::seeded(&Fight {
        defender: Some(FightTeam {
            entitys: vec![unit(-4, vec![40840711], &[24251])],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(acting_team_bonus(&managers, 2), -1);
}

#[test]
fn opening_plan_counts_an_entry_passive_that_grants_continuous_action() {
    // 9-3's 科马拉狱卒 enters with 526000342 (`1#526000342`, buff feature 709#1): the official
    // opening already planned two cards for it (capture 1218 StartDungeonReply).
    crate::test_support::init_config();
    let game = crate::test_support::game_data();
    let warden = |buffs: Vec<BuffInfo>| FightEntityInfo {
        uid: Some(-1),
        team_type: Some(2),
        current_hp: Some(100),
        skill_group1: vec![526000111, 526000112],
        passive_skill: vec![526000141, 526000142, 526000342],
        buffs,
        ..Default::default()
    };
    let fight = |buffs| Fight {
        defender: Some(FightTeam {
            entitys: vec![warden(buffs)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening = fight(Vec::new());
    let managers = BattleManagers::seeded(&opening);
    assert_eq!(opening_entry_bonus(&opening, &managers, game, 2), 1);
    assert_eq!(opening_entry_bonus(&opening, &managers, game, 1), 0);

    // Once the buff is on, the regular team bonus counts it and the entry bonus does not.
    let entered = fight(vec![BuffInfo {
        uid: Some(100),
        buff_id: Some(526000342),
        from_uid: Some(-1),
        ..Default::default()
    }]);
    let managers = BattleManagers::seeded(&entered);
    assert_eq!(opening_entry_bonus(&entered, &managers, game, 2), 0);
}
