use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        BattleManagers,
        entity::RosterLane,
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::buff_act::registry::BuffActKind,
};

pub(crate) fn route(managers: &BattleManagers, command: &mut HpCommand) -> Option<HpCommand> {
    // A skill hit, or a behavior's life loss (11-5 标定炮击 is 30005 LostLife: official 0042 splits
    // it 564 / 565 with 卡卡尼亚, configEffect 30005 on both).
    let (amount, target_uid, source_uid, origin, config_effect, damage_from) = match command {
        HpCommand::Damage(damage) => (
            &mut damage.amount,
            damage.target_uid,
            damage.source_uid,
            damage.origin,
            damage.config_effect,
            damage.hurt.damage_from,
        ),
        HpCommand::Lose(loss) => {
            let damage_from = loss.hurt?.damage_from;
            (
                &mut loss.amount,
                loss.target_uid,
                loss.source_uid,
                loss.origin,
                loss.config_effect,
                damage_from,
            )
        }
        _ => return None,
    };
    // Behavior damage is shared too: official 0042/1939 split 30005 (11-5 标定炮击) and 30014
    // (origin damage) hits with 卡卡尼亚 like skill hits. Periodic (Buff) damage is not.
    if *amount <= 0
        || managers.hp.current(target_uid) <= 0
        || !matches!(
            damage_from,
            HurtDamageFromType::Skill
                | HurtDamageFromType::Additional
                | HurtDamageFromType::SkillEffect
        )
    {
        return None;
    }
    let team = managers.entity.team_type(target_uid)?;
    // Only what the enemy deals: 兔毛手袋's 30470171 (the team loses 10% current HP, 30006) is
    // taken in full in 0042 R4. The enemy side's rules (uid -99999) count as the enemy.
    let source_team = managers.entity.team_type(source_uid).or(match source_uid {
        crate::engine::fight::rules::DEFENDER_SIDE_UID => Some(2),
        crate::engine::fight::rules::ATTACKER_SIDE_UID => Some(1),
        _ => None,
    });
    if source_team == Some(team) {
        return None;
    }
    let absorber = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid != target_uid
                && feature.owner_alive
                && managers.entity.team_type(feature.owner_uid) == Some(team)
                && managers.entity.roster_lane(feature.owner_uid) == Some(RosterLane::Main)
                && super::is_kind(feature, BuffActKind::AbsorbHurt)
        })
        .find(|feature| {
            super::injury_bank::state(managers, feature.owner_uid)
                .is_some_and(|state| state.current < state.cap)
        })?;
    let [_, rate, ..] = absorber.values.as_slice() else {
        return None;
    };
    if !(1..=1000).contains(rate) {
        return None;
    }
    let absorbed = crate::engine::damage::scale_permille(*amount, *rate);
    if absorbed <= 0 {
        return None;
    }
    *amount -= absorbed;
    // The absorber's own shields take the share first (official 1128: 474 and 710 land in
    // 卡卡尼亚's 炼金容器 shield, 1631 → 447, effect 192 shows 0 and 移情 still grows).
    Some(HpCommand::PayCost(HpLoss {
        origin,
        source_uid,
        target_uid: absorber.owner_uid,
        amount: absorbed,
        config_effect,
        hurt: Some(HurtInfoData {
            from_uid: source_uid,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::AbsorbHurt,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Damagefromabsorb as i32,
            display_amount: None,
        }),
    }))
}

#[cfg(test)]
mod tests;
