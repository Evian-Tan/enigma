use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::ex_point::{ExPointChange, ExPointCommand},
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [1])
}

/// 508's `amount` (32 buffs: `508#1`, 7-7's `508#5`).
pub fn supports_amount(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount > 0)
}

/// 508 answers nothing when the holder's moxie is already full: official 2310 shows no marker in
/// rounds 2/4 after 数感 filled it, and +4 in round 3 when it was one short.
pub fn rule_ops_unless_full(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let owner = subscriber.owner_uid;
    if managers
        .ex_point
        .maximum(owner)
        .is_some_and(|maximum| managers.ex_point.get(owner) >= maximum)
    {
        return Some(Vec::new());
    }
    rule_ops(subscriber, event)
}

pub fn rule_ops(subscriber: &BuffActSubscriber, event: &BattleEvent) -> Option<Vec<RuleOp>> {
    let [amount] = subscriber.args.as_slice() else {
        return None;
    };
    if !supports_amount(&subscriber.args) {
        return None;
    }
    if !matches!(event, BattleEvent::Kind(EventKind::RoundStartCard)) {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::Command(BattleCommand::ExPoint(
        ExPointCommand::Change(ExPointChange {
            origin: super::command_origin(subscriber)?,
            source_uid: subscriber.owner_uid,
            target_uid: subscriber.owner_uid,
            delta: *amount,
            config_effect: 0,
            effect_type: EffectType::Expointchange as i32,
        }),
    ))])
}

#[cfg(test)]
mod tests;
