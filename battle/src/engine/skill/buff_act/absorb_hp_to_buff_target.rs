//! Act 1012 AbsorbHpToBuffTarget (`1012#mark_buff#permille`): 10-4's 吸血转移 110030109.
//!
//! Official 1134: every hit of the holder that takes HP (after shields) heals each holder of the
//! mark buff (110030108, the boss) by floor(HP taken × permille / 1000), right after the hit;
//! a hit the shields swallow heals nothing, and the heal shows even at full HP.

use crate::engine::{
    manager::BattleManagers,
    skill::buff_act::{feature_kind, registry::BuffActKind},
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [mark_buff, permille] if *mark_buff > 0 && *permille > 0)
}

/// The mark holders `source_uid`'s hits heal, with the permille each heal takes.
pub(crate) fn heal_targets(managers: &BattleManagers, source_uid: i64) -> Vec<(i64, i32)> {
    let mut targets = Vec::new();
    for feature in managers.buff.active_features(&managers.hp) {
        if feature.owner_uid != source_uid
            || feature_kind(&feature) != Some(BuffActKind::AbsorbHpToBuffTarget)
        {
            continue;
        }
        let [_, mark_buff, permille] = feature.values.as_slice() else {
            continue;
        };
        for team_type in [2, 1] {
            for holder_uid in managers.entity.alive_combatants(team_type, &managers.hp) {
                if managers.buff.has_active_buff_id(holder_uid, *mark_buff) {
                    targets.push((holder_uid, *permille));
                }
            }
        }
    }
    targets
}

/// The heal one hit gives: floor(HP taken × permille / 1000).
pub(crate) fn heal_amount(hp_taken: i32, permille: i32) -> i32 {
    (i64::from(hp_taken.max(0)) * i64::from(permille) / 1000).clamp(0, i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests;
