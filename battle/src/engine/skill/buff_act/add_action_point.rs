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

/// Extra enemy AI cards from entry passives that have not granted their buff yet when the
/// opening plan is drawn. 9-3's 科马拉狱卒 enters with 526000342 (condition 0, `1#526000342`,
/// buff feature `709#1` 连续行动Ⅰ): the official opening already planned two cards for it
/// while its buff list was still empty (capture 1218 StartDungeonReply).
pub(crate) fn opening_entry_bonus(
    fight: &sonettobuf::Fight,
    managers: &BattleManagers,
    game: &config::GameDB,
    team_type: i32,
) -> i32 {
    let team = match team_type {
        1 => fight.attacker.as_ref(),
        2 => fight.defender.as_ref(),
        _ => None,
    };
    let active = managers.buff.active_features(&managers.hp);
    team.into_iter()
        .flat_map(|team| team.entitys.iter())
        .filter(|entity| plays_skills(entity))
        .map(|entity| {
            let uid = entity.uid.unwrap_or_default();
            entity
                .passive_skill
                .iter()
                .filter_map(|skill_id| game.skill_effect.get(*skill_id))
                .filter(|row| row.condition1.trim() == "0" && row.behavior_target1.trim() == "103")
                .filter_map(|row| {
                    let mut parts = row.behavior1.split('#');
                    (parts.next() == Some("1")).then_some(())?;
                    let buff_id = parts.next()?.parse::<i32>().ok()?;
                    parts.next().is_none().then_some(buff_id)
                })
                .filter(|buff_id| {
                    !active
                        .iter()
                        .any(|feature| feature.owner_uid == uid && feature.buff_id == *buff_id)
                })
                .filter_map(|buff_id| game.skill_buff.get(buff_id))
                .flat_map(|buff| {
                    buff.features
                        .split('|')
                        .filter_map(|feature| {
                            let (code, amount) = feature.split_once('#')?;
                            (code.trim() == "709").then(|| amount.trim().parse::<i32>().ok())?
                        })
                        .collect::<Vec<_>>()
                })
                .sum::<i32>()
        })
        .sum()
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
                return limited.insert(amount).then_some(amount);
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
