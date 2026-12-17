use super::*;
use crate::engine::{
    fight::defender::Defender,
    manager::hp::{HpCommand, HpLoss},
    runtime::record::FrameItem,
};

// Official 0056 (厄险 8-19, battle 2811): the hit that empties 281101's first bar is followed,
// inside the hitting step, by the bar-2 passive 222001543, trigger 2220002's Summon step
// (999 + 86 of 281102 at position 2), the summon's entry passive 222001642, then the Prompt step.
#[test]
fn the_gamble_boss_second_bar_runs_its_passive_then_its_trigger_steps() {
    crate::test_support::init_config();
    let boss = Defender::test_monster(281101, -1, 1, 2).unwrap();
    assert_eq!(boss.attr.and_then(|attr| attr.multi_hp_num), Some(2));
    let boss_hp = boss.current_hp.unwrap();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(2811),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![boss],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    // As at battle start: the trigger table's summons are compiled with the roster.
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 2811,
            current_round: 3,
            ..Default::default()
        },
        [RuleOp::Command(BattleCommand::Hp(HpCommand::OriginDamage(
            HpLoss {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "Damage"),
                },
                source_uid: 10,
                target_uid: -1,
                amount: boss_hp,
                config_effect: -1,
                hurt: None,
            },
        )))],
    )
    .unwrap();

    assert_eq!(managers.hp.segment(-1), Some(2));
    let hit = result.frames.first().expect("the hit's frame");
    let mut steps = Vec::new();
    for item in &hit.items {
        match item {
            FrameItem::Change(change) => {
                if let BattleChange::Hp(changes) = change.as_ref()
                    && changes.next_segment.is_some()
                {
                    steps.push("bar".to_owned());
                }
            }
            FrameItem::Child(child) => match &child.owner {
                FrameOwner::Skill { skill_id, .. } => steps.push(skill_id.to_string()),
                FrameOwner::EventRule => {
                    let mut parts = Vec::new();
                    for item in &child.items {
                        if let FrameItem::Change(change) = item {
                            match change.as_ref() {
                                BattleChange::EffectMarker(marker) => {
                                    parts.push(format!("999:{}", marker.effect_num))
                                }
                                BattleChange::Entity(entity) => parts.push(format!(
                                    "86:{}@{}",
                                    entity.entity.model_id.unwrap_or_default(),
                                    entity.entity.position.unwrap_or_default()
                                )),
                                _ => {}
                            }
                        }
                    }
                    if !parts.is_empty() {
                        steps.push(parts.join("+"));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    assert_eq!(
        steps,
        [
            "bar",
            "222001543",
            "999:222000201+86:281102@2",
            "222001642",
            "999:222000202",
        ]
    );
    let summoned = managers
        .entity
        .alive_combatants(2, &managers.hp)
        .into_iter()
        .find(|uid| *uid != -1)
        .expect("the trigger summon stays on the field");
    assert_eq!(managers.entity.model_id(summoned), Some(281102));
}
