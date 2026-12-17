use crate::catalog::BattleCatalog;
use crate::engine::{
    event::payload::BattleEvent, manager::BattleManagers, skill::subscriber::BuffActSubscriber,
};

use super::{BuffActRuleOp, is_kind, owner_attack_expiry, registry::BuffActKind};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount > 0)
}

pub(super) fn supports_carrier(
    game: &config::GameDB,
    buff: &config::skill_buff::SkillBuff,
) -> bool {
    buff.effect_count > 0 && BattleCatalog::owner_attack_expiry(game, buff) || permanent(buff)
}

/// A carrier with neither a duration nor a use count: 4-16 关卡规则「友谊至上」620231 `610#1`
/// keeps every hero attack at 1 for the whole fight (official 0546).
fn permanent(buff: &config::skill_buff::SkillBuff) -> bool {
    buff.during_time == 0 && buff.effect_count == 0
}

pub(crate) fn attack_amount(
    managers: &BattleManagers,
    source_uid: i64,
    targets: &[i64],
) -> Option<i32> {
    if targets.is_empty()
        || !managers
            .buff
            .has_buff_act_kind(source_uid, BuffActKind::FixedDamage)
    {
        return None;
    }
    let mut features = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == source_uid
                && feature.owner_alive
                && feature.amount > 0
                && is_kind(feature, BuffActKind::FixedDamage)
        });
    let feature = features.next().filter(|_| features.next().is_none())?;
    // A use-counted carrier is only evidenced on single-target hits; a permanent one fixes every
    // hit of the attack (0546: 往日所寻求 deals 1 to each of its two targets).
    let permanent_carrier = managers
        .catalog()
        .game_data()
        .skill_buff
        .get(feature.buff_id)
        .is_some_and(permanent);
    if !permanent_carrier && !matches!(targets, [_]) {
        return None;
    }
    feature.values.get(1).copied()
}

pub(super) fn expiry_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    owner_attack_expiry::rule_ops(managers, subscriber, event)
}

#[cfg(test)]
mod tests;
