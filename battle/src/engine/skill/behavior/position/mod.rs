use crate::engine::{
    manager::entity::position::{MoveBackCommand, MoveFrontCommand},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            (behavior.spec.kind, behavior.args.as_slice()),
            (BehaviorKind::MoveFront, [distance]) if matches!(*distance, 1..=4 | 99)
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::MoveFront(
                MoveFrontCommand {
                    origin: super::command_origin(behavior).expect("registered behavior"),
                    target_uid: context.target_uid,
                    distance: behavior.args[0],
                    config_effect: if matches!(
                        context.source_uid,
                        crate::engine::fight::rules::ATTACKER_SIDE_UID
                            | crate::engine::fight::rules::DEFENDER_SIDE_UID
                    ) {
                        0
                    } else {
                        behavior.spec.key.opcode
                    },
                },
            ))]
        })
    }
}

pub(super) struct MoveBackHandler;

impl BehaviorHandler for MoveBackHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.spec.kind == BehaviorKind::MoveBack
            && behavior.raw_arity == 1
            && matches!(behavior.arg(0), Some(1..=3))
    }

    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 1 && behavior.arg(0).is_some_and(|distance| distance > 3)
    }

    /// Back N slots, one swap with the next living ally behind per slot. 12-3 104331331
    /// "60062#2" in official 1704 (2026-12-15): 小叶尼塞 in slot 3 goes to 4 and 小瑞安侬 to 3 —
    /// one MOVEBACK, as nobody stood behind slot 4.
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        let distance = behavior.arg(0)?;
        Some(
            (0..distance)
                .map(|_| {
                    RuleOp::Command(BattleCommand::MoveBack(MoveBackCommand {
                        origin,
                        target_uid: context.target_uid,
                    }))
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests;
