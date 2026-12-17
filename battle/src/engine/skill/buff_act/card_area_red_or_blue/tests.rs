use super::*;

#[test]
fn zones_count_from_both_ends_of_the_hand() {
    // Twelve cards and zones of four, as in the captured round with 梁月 at portray 1. Index 0
    // is the rightmost card on screen, so the right zone comes first.
    let zones: Vec<i32> = (0..12).map(|index| zone(index, 12, 4)).collect();
    assert_eq!(zones, [2, 2, 2, 2, 0, 0, 0, 0, 1, 1, 1, 1]);
    // Seven cards: the middle one is in both zones.
    let zones: Vec<i32> = (0..7).map(|index| zone(index, 7, 4)).collect();
    assert_eq!(zones, [2, 2, 2, 3, 1, 1, 1]);
    // A short hand is one overlap.
    assert_eq!((0..3).map(|index| zone(index, 3, 4)).collect::<Vec<_>>(), [3, 3, 3]);
    // No zones without a size, and nothing past the hand.
    assert_eq!(zone(0, 5, 0), 0);
    assert_eq!(zone(5, 5, 3), 0);
}

#[test]
fn arguments_follow_the_buff_data() {
    assert!(supports(&[4, 1, 1, 1, 2, 3, 5, 6]));
    assert!(supports(&[3, 1, 1, 1, 2, 3, 5, 6, 10]));
    // 231020131 carries 896#0#0#0#0: zones of size 0 do nothing.
    assert!(supports(&[0, 0, 0, 0]));
    assert!(!supports(&[4, 1]));

    let rule = CardAreaRule::from_args(7, &[4, 1, 1, 1, 2, 3, 5, 6]).unwrap();
    assert_eq!(rule.size, 4);
    assert_eq!(rule.rank_bonus, 1);
    assert_eq!(rule.statuses, [1, 2, 3, 5, 6]);
}

#[test]
fn strong_beam_buffs_subscribe_to_the_submitted_action_queue() {
    use crate::engine::event::kind::EventKind;
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    // 31100133: 强梁既出 at portray 1+; 31100562: the version captured on 2026-12-12.
    for buff_id in [31_100_133, 31_100_562] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1),
                    buffs: vec![BuffInfo {
                        uid: Some(500),
                        buff_id: Some(buff_id),
                        from_uid: Some(1),
                        duration: Some(4),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let subscribers = crate::engine::skill::subscriber::for_active_buffs(
            &managers,
            EventKind::ActionQueueSubmitted,
        );
        assert!(
            subscribers
                .iter()
                .any(|subscriber| subscriber.key.definition.opcode == 896),
            "buff {buff_id}: {subscribers:?}"
        );
        let rule = active(&managers, 1).expect("the zone rule is visible to the team");
        assert_eq!((rule.owner_uid, rule.size), (1, 4));
    }
}

#[test]
fn only_left_and_overlap_cards_lengthen_listed_statuses() {
    let rule = CardAreaRule::from_args(7, &[4, 1, 1, 1, 2, 3, 5, 6]).unwrap();
    // 除厄 is buff type 5 (状态增益).
    assert_eq!(rule.duration_bonus_for(LEFT, 5), 1);
    assert_eq!(rule.duration_bonus_for(BOTH, 5), 1);
    assert_eq!(rule.duration_bonus_for(RIGHT, 5), 0);
    assert_eq!(rule.duration_bonus_for(0, 5), 0);
    // Type 10 (力场) only counts for the destiny versions that list it.
    assert_eq!(rule.duration_bonus_for(LEFT, 10), 0);
    let destiny = CardAreaRule::from_args(7, &[4, 1, 1, 1, 2, 3, 5, 6, 10]).unwrap();
    assert_eq!(destiny.duration_bonus_for(LEFT, 10), 1);
}

#[test]
fn the_duration_bonus_reaches_every_kind_of_grant() {
    use crate::engine::{
        manager::buff::{BuffCommand, BuffGrant, SharedAttributeGrant, SourceRelativeBuffGrant},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let grant = |buff_id| BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: 1,
        target_uid: 2,
        buff_id,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
        extra_rounds: 0,
    };
    // 慷慨之歌 rides a shared-attribute grant, 心理慰藉 a plain one (60039), and a batch holds two.
    let mut ops = vec![
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantSharedAttribute(
            SharedAttributeGrant {
                grant: grant(30870311),
                attr_snapshots: Vec::new(),
                relation: None,
            },
        ))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant(30800112)))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantSourceRelative(
            SourceRelativeBuffGrant {
                grant: grant(305211),
                act_info: Vec::new(),
                relation: None,
            },
        ))),
        RuleOp::Command(BattleCommand::BuffBatch(vec![
            BuffCommand::Grant(grant(31100201)),
            BuffCommand::GrantUsingChildUid(grant(31100201)),
        ])),
    ];
    let mut seen = Vec::new();
    for op in &mut ops {
        for_each_grant_mut(op, &mut |grant| {
            grant.extra_rounds += 1;
            seen.push(grant.buff_id);
        });
    }
    assert_eq!(seen, [30870311, 30800112, 305211, 31100201, 31100201]);

    // The categories behind the statuses of the 2026-12-14 capture: stats up, positive status,
    // stats down; a shield (7) is not on 强梁既出's list.
    assert_eq!(buff_category(30870311), Some(1));
    assert_eq!(buff_category(30800112), Some(5));
    assert_eq!(buff_category(305211), Some(2));
    assert_eq!(buff_category(30470153), Some(7));
}
