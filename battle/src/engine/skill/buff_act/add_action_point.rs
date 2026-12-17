use std::collections::HashSet;

use crate::engine::manager::{BattleManagers, buff::ActiveBuffFeature};

use super::{feature_kind, registry::BuffActKind};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount != 0)
}

pub(crate) fn team_bonus(managers: &BattleManagers, team_type: i32) -> i32 {
    team_bonus_where(managers, team_type, |_| true)
}

/// The enemy side's action-point changes for its AI cards. A unit with no skill to play adds no
/// action of its own (20811's summon 281102 played nothing, capture 1100), so a reduction it
/// carries (the skill-less parts of 梦境矩阵) cancels no other unit's card.
pub(crate) fn acting_team_bonus(managers: &BattleManagers, team_type: i32) -> i32 {
    team_bonus_where(managers, team_type, |owner_uid| {
        managers.entity.identity(owner_uid).is_some_and(plays_skills)
    })
}

/// Whether a unit has any skill the AI could play.
pub(crate) fn plays_skills(entity: &sonettobuf::FightEntityInfo) -> bool {
    !entity.skill_group1.is_empty()
        || !entity.skill_group2.is_empty()
        || entity.ex_skill.is_some_and(|skill_id| skill_id > 0)
}

fn team_bonus_where(
    managers: &BattleManagers,
    team_type: i32,
    owner_counts: impl Fn(i64) -> bool,
) -> i32 {
    let mut limited = HashSet::new();
    managers
        .buff
        .active_features(&managers.hp)
        .iter()
        .filter(|feature| feature.team_type == team_type && owner_counts(feature.owner_uid))
        .filter_map(|feature| {
            let (kind, amount) = contribution(feature)?;
            if kind == BuffActKind::BuffAddActLimit {
                let configured_type = managers.catalog().buff_type_id(feature.buff_id);
                let buff_type = if configured_type == 0 {
                    feature.buff_id
                } else {
                    configured_type
                };
                return limited.insert((buff_type, amount)).then_some(amount);
            }
            Some(amount)
        })
        .sum()
}

fn contribution(feature: &ActiveBuffFeature) -> Option<(BuffActKind, i32)> {
    let [_, amount] = feature.values.as_slice() else {
        return None;
    };
    match feature_kind(feature)? {
        kind @ (BuffActKind::BuffAddAct | BuffActKind::BuffAddActLimit) if feature.owner_alive => {
            Some((kind, amount * feature.amount))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
