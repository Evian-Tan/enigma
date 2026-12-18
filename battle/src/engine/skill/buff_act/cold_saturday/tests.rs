use super::*;

#[test]
fn arguments_follow_the_buff_features() {
    // 31160121: 947#31160101#2, 31160141: 950#31160099#1#31160101,
    // 31160100: 948#500#200#1#31160099, 31160131: 949#500#31160101.
    assert!(supports_add_self_skill3_card(&[31160101, 2]));
    assert!(supports_consume_buff_add_self_skill3_card(&[31160099, 1, 31160101]));
    assert!(supports_cold_saturday_hurt(&[500, 200, 1, 31160099]));
    assert!(supports_cold_saturday_pro(&[500, 31160101]));
    assert!(!supports_add_self_skill3_card(&[31160101]));
    assert!(!supports_cold_saturday_hurt(&[500, 200, 0, 31160099]));
}

mod hand_over {
    use super::*;
    use crate::engine::{
        event::{kind::EventKind, payload::EntityDiedEvent},
        skill::subscriber::for_active_buffs,
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    const SCALE: i32 = 31_160_100;
    const NEST: i32 = 31_160_099;
    const PRO: i32 = 31_160_131;

    fn scale(uid: i64, layers: i32) -> BuffInfo {
        BuffInfo {
            uid: Some(uid),
            buff_id: Some(SCALE),
            from_uid: Some(1),
            count: Some(layers),
            layer: Some(layers),
            ..Default::default()
        }
    }

    fn entity(uid: i64, team: i32, position: i32, hp: i32, attack: i32) -> FightEntityInfo {
        FightEntityInfo {
            uid: Some(uid),
            model_id: Some(if team == 1 { 3116 } else { 120_393_112 }),
            team_type: Some(team),
            position: Some(position),
            current_hp: Some(hp),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                attack: Some(attack),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// 冷周六 (uid 1) against four enemies shaped like the 0132 capture's stage:
    /// a weaker boss in front (-1) and three minions of equal attack (-2..-4).
    fn fight(hp: [i32; 4], buffs: [Vec<BuffInfo>; 4]) -> Fight {
        let [b1, b2, b3, b4] = buffs;
        let enemy = |uid: i64, position: i32, attack: i32, buffs: Vec<BuffInfo>| FightEntityInfo {
            buffs,
            ..entity(uid, 2, position, hp[(position - 1) as usize], attack)
        };
        Fight {
            version: Some(6),
            attacker: Some(FightTeam {
                entitys: vec![entity(1, 1, 1, 9_000, 1_733)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    enemy(-1, 1, 1_012, b1),
                    enemy(-2, 2, 1_029, b2),
                    enemy(-3, 3, 1_029, b3),
                    enemy(-4, 4, 1_029, b4),
                ],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn subscriber(managers: &BattleManagers, kind: EventKind, owner: i64) -> BuffActSubscriber {
        for_active_buffs(managers, kind)
            .into_iter()
            .find(|subscriber| subscriber.key.definition.opcode == 948 && subscriber.owner_uid == owner)
            .unwrap_or_else(|| panic!("石棉鳞片 on {owner} must answer {kind:?}"))
    }

    /// The ops of `dead`'s scales on its death. `fight` is the field just before it, as the
    /// engine's death dispatch still lists the fallen.
    fn death_ops(managers: &BattleManagers, fight: &Fight, dead: i64) -> Vec<RuleOp> {
        let pool = TargetPool::from_fight(fight);
        let subscriber = subscriber(managers, EventKind::EntityDied, dead);
        let event = BattleEvent::EntityDied(EntityDiedEvent { source_uid: 1, target_uid: dead });
        cold_saturday_hurt_ops(
            managers,
            &pool,
            &mut RoundDeterminism::default(),
            &subscriber,
            Some(&event),
        )
        .expect("石棉鳞片 answers its bearer's death")
    }

    fn round_end_ops(managers: &BattleManagers, fight: &Fight, bearer: i64) -> Vec<RuleOp> {
        let pool = TargetPool::from_fight(fight);
        let subscriber = subscriber(managers, EventKind::RoundEnd, bearer);
        cold_saturday_hurt_ops(
            managers,
            &pool,
            &mut RoundDeterminism::default(),
            &subscriber,
            Some(&BattleEvent::Kind(EventKind::RoundEnd)),
        )
        .expect("石棉鳞片 settles at round end")
    }

    fn grants(ops: &[RuleOp]) -> Vec<(i64, i32, Option<i32>)> {
        ops.iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => {
                    Some((grant.target_uid, grant.buff_id, grant.amount))
                }
                _ => None,
            })
            .collect()
    }

    fn consumes(ops: &[RuleOp]) -> Vec<(i64, BuffSelector, i32)> {
        ops.iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume))) => {
                    Some((consume.target_uid, consume.selector, consume.amount))
                }
                _ => None,
            })
            .collect()
    }

    fn hits(ops: &[RuleOp]) -> Vec<i64> {
        ops.iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))) => Some(loss.target_uid),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_fallen_bearer_hands_every_scale_to_the_strongest_teammate() {
        crate::test_support::init_config();
        // -3 falls carrying 2 scales: -2 and -4 out-hit the boss, and -2 stands in front.
        let battle = fight(
            [5_000, 3_000, 0, 3_000],
            [Vec::new(), Vec::new(), vec![scale(900, 2)], Vec::new()],
        );
        let managers = BattleManagers::seeded(&battle);
        let ops = death_ops(&managers, &battle, -3);
        assert_eq!(grants(&ops), vec![(-2, SCALE, Some(2))]);
        assert!(ops.iter().all(|op| matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) if grant.source_uid == 1
        )));
    }

    #[test]
    fn the_fallen_and_the_dead_inherit_nothing() {
        crate::test_support::init_config();
        // Only the boss is left standing besides the bearer: it takes the scales.
        let boss_left = fight([5_000, 0, 0, 0], [Vec::new(), Vec::new(), vec![scale(900, 3)], Vec::new()]);
        let managers = BattleManagers::seeded(&boss_left);
        assert_eq!(grants(&death_ops(&managers, &boss_left, -3)), vec![(-1, SCALE, Some(3))]);

        // The last enemy takes its scales with it.
        let last = fight([0, 0, 0, 0], [Vec::new(), Vec::new(), vec![scale(900, 3)], Vec::new()]);
        let managers = BattleManagers::seeded(&last);
        assert!(death_ops(&managers, &last, -3).is_empty());
    }

    #[test]
    fn scales_under_the_ultimate_turn_into_cards_when_the_bearer_falls() {
        crate::test_support::init_config();
        let pro = BuffInfo {
            uid: Some(901),
            buff_id: Some(PRO),
            from_uid: Some(1),
            duration: Some(1),
            ..Default::default()
        };
        let battle = fight(
            [5_000, 3_000, 0, 3_000],
            [Vec::new(), Vec::new(), vec![scale(900, 2), pro], Vec::new()],
        );
        let managers = BattleManagers::seeded(&battle);
        let ops = death_ops(&managers, &battle, -3);
        assert!(grants(&ops).is_empty());
        assert_eq!(consumes(&ops), vec![(-3, BuffSelector::Uid(900), 2)]);
        assert!(ops.iter().any(|op| matches!(
            op,
            RuleOp::EffectMarker(marker)
                if marker.target_uid == -3
                    && marker.effect_num == 2
                    && marker.reserve_str.as_deref() == Some("1")
        )));
        let dealt = ops
            .iter()
            .filter(|op| matches!(
                op,
                RuleOp::Command(BattleCommand::Card(CardCommand::AddGenerated(card)))
                    if card.target_uid == 1 && card.skill_id == 31_160_101
            ))
            .count();
        assert_eq!(dealt, 2);
    }

    #[test]
    fn a_surviving_bearer_spends_one_scale_into_the_nest() {
        crate::test_support::init_config();
        let battle = fight([9_000, 3_000, 3_000, 3_000], [vec![scale(900, 3)], Vec::new(), Vec::new(), Vec::new()]);
        let managers = BattleManagers::seeded(&battle);
        let ops = round_end_ops(&managers, &battle, -1);
        assert_eq!(hits(&ops), vec![-1]);
        assert_eq!(grants(&ops), vec![(1, NEST, Some(1))]);
        assert_eq!(consumes(&ops), vec![(-1, BuffSelector::Uid(900), 1)]);
        assert!(!ops.iter().any(|op| matches!(op, RuleOp::MarkBuffActFired { .. })));
    }

    #[test]
    fn a_bearer_felled_by_its_own_hit_hands_over_before_spending() {
        crate::test_support::init_config();
        // Round 000258 of the 0132 capture: the hit kills -1, which carries 3 scales.
        let alive = fight([10, 3_000, 3_000, 0], [vec![scale(900, 3)], Vec::new(), Vec::new(), Vec::new()]);
        let managers = BattleManagers::seeded(&alive);
        let ops = round_end_ops(&managers, &alive, -1);
        assert!(matches!(
            ops.first(),
            Some(RuleOp::MarkBuffActFired { owner_uid: -1, buff_uid: 900, key }) if *key == FALLING
        ));
        assert_eq!(hits(&ops), vec![-1]);
        assert!(grants(&ops).is_empty() && consumes(&ops).is_empty());

        // When it falls, all 3 scales go to -2 (the strongest, in front of -3), the hit's
        // spend follows, and -2, behind the bearer, settles them in the same round end.
        let fallen = fight([0, 3_000, 3_000, 0], [vec![scale(900, 3)], Vec::new(), Vec::new(), Vec::new()]);
        let mut managers = BattleManagers::seeded(&fallen);
        managers.mark_buff_act_fired(-1, 900, FALLING);
        let ops = death_ops(&managers, &alive, -1);
        assert_eq!(
            grants(&ops),
            vec![(-2, SCALE, Some(3)), (1, NEST, Some(1)), (1, NEST, Some(1))]
        );
        assert_eq!(
            consumes(&ops),
            vec![(-1, BuffSelector::Uid(900), 1), (-2, BuffSelector::ExactId(SCALE), 1)]
        );
        assert_eq!(hits(&ops), vec![-2]);
    }

    #[test]
    fn an_heir_already_passed_or_already_scaled_settles_on_its_own() {
        crate::test_support::init_config();
        // The heir stands in front of the bearer: the pass has already gone by it.
        let before = fight([3_000, 10, 0, 0], [Vec::new(), vec![scale(900, 2)], Vec::new(), Vec::new()]);
        let after = fight([3_000, 0, 0, 0], [Vec::new(), vec![scale(900, 2)], Vec::new(), Vec::new()]);
        let mut managers = BattleManagers::seeded(&after);
        managers.mark_buff_act_fired(-2, 900, FALLING);
        let ops = death_ops(&managers, &before, -2);
        assert_eq!(grants(&ops)[0], (-1, SCALE, Some(2)));
        assert!(hits(&ops).is_empty());

        // The heir already carries scales: its own subscriber settles them.
        let buffs = || [vec![scale(900, 2)], vec![scale(901, 1)], Vec::new(), Vec::new()];
        let before = fight([10, 3_000, 0, 0], buffs());
        let mut managers = BattleManagers::seeded(&fight([0, 3_000, 0, 0], buffs()));
        managers.mark_buff_act_fired(-1, 900, FALLING);
        let ops = death_ops(&managers, &before, -1);
        assert_eq!(grants(&ops)[0], (-2, SCALE, Some(2)));
        assert!(hits(&ops).is_empty());
    }
}
