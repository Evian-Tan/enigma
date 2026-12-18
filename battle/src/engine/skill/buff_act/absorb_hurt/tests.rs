use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::hp::{DamageEffectKind, HpDamage},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn redirects_the_configured_share_before_the_ally_damage() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, Vec::new()),
                entity(
                    11,
                    vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(30800131),
                            from_uid: Some(11),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(30800141),
                            from_uid: Some(11),
                            act_common_params: Some("770#0#300".to_owned()),
                            ..Default::default()
                        },
                    ],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let mut command = HpCommand::Damage(HpDamage {
        origin,
        source_uid: -1,
        target_uid: 10,
        amount: 400,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 1,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Damage as i32,
            display_amount: None,
        },
        leech: None,
    });

    let routed = route(&managers, &mut command);

    assert!(matches!(
        (routed, command),
        (
            Some(HpCommand::PayCost(HpLoss {
                target_uid: 11,
                amount: 200,
                hurt: Some(HurtInfoData {
                    damage_from: HurtDamageFromType::AbsorbHurt,
                    ..
                }),
                ..
            })),
            HpCommand::Damage(HpDamage {
                target_uid: 10,
                amount: 200,
                ..
            })
        )
    ));
}

// 11-5 标定炮击 is a behavior life loss (30005) from the enemy side's rule (uid -99999): official
// 0042 splits it with 卡卡尼亚. 兔毛手袋's own team loss (30006, from an ally) is not shared.
#[test]
fn enemy_behavior_loss_is_shared_but_an_allys_is_not() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, Vec::new()),
                entity(
                    11,
                    vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(30800131),
                            from_uid: Some(11),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(30800141),
                            from_uid: Some(11),
                            act_common_params: Some("770#0#300".to_owned()),
                            ..Default::default()
                        },
                    ],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let loss = |source_uid, config_effect| {
        HpCommand::Lose(HpLoss {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(30005, "LostLife"),
            },
            source_uid,
            target_uid: 10,
            amount: 1_129,
            config_effect,
            hurt: Some(HurtInfoData {
                from_uid: source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            }),
        })
    };

    let mut enemy = loss(crate::engine::fight::rules::DEFENDER_SIDE_UID, 30005);
    let routed = route(&managers, &mut enemy);
    assert!(matches!(
        (routed, enemy),
        (
            Some(HpCommand::PayCost(HpLoss { target_uid: 11, amount: 564, config_effect: 30005, .. })),
            HpCommand::Lose(HpLoss { target_uid: 10, amount: 565, .. })
        )
    ));

    let mut ally = loss(11, 30006);
    assert!(route(&managers, &mut ally).is_none());
    assert!(matches!(ally, HpCommand::Lose(HpLoss { amount: 1_129, .. })));
}
