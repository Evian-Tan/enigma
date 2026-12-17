use crate::engine::diagnostics::{self, TraceArea};
use crate::engine::manager::{
    buff::{ActiveBuffFeature, BuffManager},
    hp::{HpCommand, HpManager},
};

use super::{is_kind, registry::BuffActKind};

pub fn amount(buffs: &BuffManager, hp: &HpManager, owner_uid: i64) -> Option<i32> {
    buffs
        .active_features(hp)
        .iter()
        .find_map(|feature| amount_from_feature(feature, owner_uid))
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount >= 0)
}

pub fn resolve_command(buffs: &BuffManager, hp: &HpManager, mut command: HpCommand) -> HpCommand {
    let damage = match &mut command {
        HpCommand::Damage(damage) => Some((damage.target_uid, &mut damage.amount)),
        // A kill (60018) takes the whole HP whatever caps the holder's damage: 5-20's boss
        // 入场击杀 1144005 removes the hidden -8 through its 511#0 (official 1109 R9, 66219).
        HpCommand::Lose(loss)
            if loss.hurt.as_ref().is_some_and(|hurt| {
                hurt.hurt_effect_type != sonettobuf::effect_type_enum::EffectType::Kill as i32
            }) =>
        {
            Some((loss.target_uid, &mut loss.amount))
        }
        _ => None,
    };
    if let Some((target_uid, damage)) = damage
        && *damage > 0
        && let Some(amount) = amount(buffs, hp, target_uid)
    {
        if diagnostics::enabled(TraceArea::Damage) {
            eprintln!(
                "fixed hurt target={} input={} output={amount}",
                target_uid, *damage
            );
        }
        *damage = amount;
    }
    command
}

fn amount_from_feature(feature: &ActiveBuffFeature, owner_uid: i64) -> Option<i32> {
    // 907 ImmunityDamage: every hit on the holder resolves to 0 (official 0549 9-18 R1).
    if feature.owner_uid == owner_uid && is_kind(feature, BuffActKind::ImmunityDamage) {
        return Some(0);
    }
    (feature.owner_uid == owner_uid && is_kind(feature, BuffActKind::FixedHurt))
        .then_some(feature.values.as_slice())
        .and_then(|values| match values {
            [_, amount] if *amount >= 0 => Some(*amount),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::BuffActKind;
    use crate::engine::manager::BattleManagers;

    #[test]
    fn a_round_one_immunity_holder_takes_every_hit_as_zero() {
        crate::test_support::init_config();
        let entity = |uid, buffs| FightEntityInfo {
            uid: Some(uid),
            position: Some(1),
            current_hp: Some(10),
            attr: Some(HeroAttribute {
                hp: Some(10),
                ..Default::default()
            }),
            buffs,
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, vec![])],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                // 9-18 愚人颂 boss 4260007 opens with 926000012「前1个回合不会受到伤害」(act 907).
                entitys: vec![entity(
                    -1,
                    vec![BuffInfo {
                        uid: Some(1045),
                        buff_id: Some(926_000_012),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                )],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        assert!(managers.buff.has_buff_act_kind(-1, BuffActKind::ImmunityDamage));
        assert_eq!(super::amount(&managers.buff, &managers.hp, -1), Some(0));
        assert_eq!(super::amount(&managers.buff, &managers.hp, 10), None);
    }
}
