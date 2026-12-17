use super::*;
use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

#[test]
fn battle_rule_cast_belongs_directly_to_round_start_settlement() {
    init_config();
    let battle_rule = 116385000;
    let first_assist_rule = 1152001;
    let second_assist_rule = 40140201;
    let hero_passive = 40;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                passive_skill: vec![hero_passive],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let rule_skills = [first_assist_rule, battle_rule, second_assist_rule];
    managers
        .battle_rule
        .extend_owned_skills(rule_skills.map(|skill_id| OwnedBattleSkill {
            owner_uid: ATTACKER_SIDE_UID,
            skill_id,
        }));
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), rule_skills, []);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: hero_passive,
        slots: vec![slot],
    });

    let round = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
    )
    .unwrap();

    let settlement = round
        .steps
        .frames
        .iter()
        .find(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement))
        .unwrap();
    fn cast(item: &FrameItem, scoped: bool) -> Option<(i64, i32, bool)> {
        let FrameItem::Child(frame) = item else {
            return None;
        };
        match frame.owner {
            FrameOwner::Skill {
                source_uid,
                skill_id,
                ..
            } => Some((source_uid, skill_id, scoped)),
            FrameOwner::SetupSide(SetupSide::Attacker) => {
                let [child] = frame.items.as_slice() else {
                    return None;
                };
                cast(child, true)
            }
            _ => None,
        }
    }
    let casts = settlement
        .items
        .iter()
        .filter_map(|item| cast(item, false))
        .collect::<Vec<_>>();
    assert_eq!(
        casts,
        [
            (10, hero_passive, true),
            (ATTACKER_SIDE_UID, first_assist_rule, true),
            (ATTACKER_SIDE_UID, battle_rule, false),
            (ATTACKER_SIDE_UID, second_assist_rule, true),
        ],
    );
    assert!(managers.buff.has_buff_id(10, 31440113));
    assert!(managers.buff.has_buff_id(10, 115200101));
    assert!(managers.buff.has_buff_id(10, 40140201));
    assert_eq!(managers.ex_point.get(10), 1);
}

#[test]
fn signal_flare_rule_adds_its_card_after_the_deal_every_second_round_from_round_two() {
    // 12-11 §战中规则发信号弹 104331001: "45105#2#2" -> 50031#104331003 (空袭制导).
    // Official 1629/1715: the card comes at the starts of rounds 2/4/6/8/10, as a
    // Fightstep holding the rule's step, after Dealcard1 and before Cardspush.
    use crate::engine::{
        fight::versions::FightVersion,
        mechanic::card::DealLimit,
        runtime::schedule::start::{deal_round_start, settle_round_start},
    };
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let flare_rule = 104331001;
    let flare_card = 104331003;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [flare_rule], []);
    let round_start = |round: i32| {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .battle_rule
            .extend_owned_skills([OwnedBattleSkill {
                owner_uid: ATTACKER_SIDE_UID,
                skill_id: flare_rule,
            }]);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: Vec::new(),
                draw_pile: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                }],
                deck_num: 1,
            }))
            .unwrap();
        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            current_round: round,
            ..Default::default()
        };
        let started =
            settle_round_start(&mut managers, &pool, &catalog, &mut determinism, context, &[])
                .unwrap();
        let (_, next_round, _, _) = deal_round_start(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            context,
            started,
            DealLimit {
                hand_size: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_wire_fixture(
            &next_round.frames,
            FightVersion::V7,
        )
        .unwrap();
        let in_hand = managers
            .card
            .hand()
            .iter()
            .any(|card| card.skill_id == Some(flare_card) && card.temp_card == Some(true));
        (steps, in_hand)
    };
    let first_effect = |step: &sonettobuf::FightStep| {
        step.act_effect
            .first()
            .and_then(|effect| effect.effect_type)
    };

    for round in [1, 3] {
        let (steps, in_hand) = round_start(round);
        assert!(!in_hand, "round {round}");
        assert!(
            steps.iter().all(|step| first_effect(step) != Some(EffectType::Fightstep as i32)),
            "round {round}"
        );
    }
    for round in [2, 4] {
        let (steps, in_hand) = round_start(round);
        assert!(in_hand, "round {round}");
        let index = |kind: EffectType| {
            steps
                .iter()
                .position(|step| first_effect(step) == Some(kind as i32))
                .unwrap_or_else(|| panic!("round {round}: no {kind:?}"))
        };
        let (deal, wrapper, push) = (
            index(EffectType::Dealcard1),
            index(EffectType::Fightstep),
            index(EffectType::Cardspush),
        );
        assert!(deal < wrapper && wrapper < push, "round {round}: {deal} {wrapper} {push}");
        let cast = steps[wrapper].act_effect[0].fight_step.as_ref().unwrap();
        assert_eq!(cast.act_id, Some(flare_rule));
        assert_eq!(
            cast.act_effect
                .iter()
                .map(|effect| (effect.effect_type, effect.config_effect))
                .collect::<Vec<_>>(),
            [
                (Some(EffectType::Spcardadd as i32), Some(50031)),
                (Some(EffectType::Changetotempcard as i32), Some(50031)),
            ]
        );
        assert_eq!(cast.act_effect[0].effect_num, Some(flare_card));
    }
}
