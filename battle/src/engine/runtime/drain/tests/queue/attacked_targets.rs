use super::*;

// 10-22's boss card 统筹仪式 110160121 hits 2 heroes, then "20022#90322#2" on target 204 after
// condition 208 gives random statuses from 【状态异常集合】. Official 1024/1040 (11 casts): each
// hit hero gets 2, not only the selected one.
const RITUAL: i32 = 110160121;
const STATUS_POOL: [i32; 5] = [5052, 90062, 90152, 90222, 90232];

#[test]
fn a_two_target_ritual_gives_each_hit_hero_two_statuses() {
    crate::test_support::init_config();
    let hero = |uid: i64, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![hero(10, 1), hero(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(100_000),
                skill_group1: vec![RITUAL],
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [RITUAL], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: RITUAL,
    }
    .into();
    invocation.target = SkillTarget::Explicit(10);
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    for uid in [10, 11] {
        let statuses = STATUS_POOL
            .iter()
            .filter(|buff_id| managers.buff.has_active_buff_id(uid, **buff_id))
            .count();
        assert_eq!(statuses, 2, "hero {uid}");
    }
}
