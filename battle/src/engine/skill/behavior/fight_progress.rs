use crate::engine::{
    manager::fight_progress::{FightProgressCommand, FightProgressValueCommand},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct InitializeHandler;

impl BehaviorHandler for InitializeHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            behavior.args.as_slice(),
            [initial, max, show_id, progress_id]
                if *max > 0
                    && (0..=*max).contains(initial)
                    && *show_id > 0
                    && *progress_id > 0
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::FightProgress(
                FightProgressCommand {
                    origin: super::command_origin(behavior).expect("registered behavior"),
                    initial: behavior.args[0],
                    max: behavior.args[1],
                    show_id: behavior.args[2],
                    progress_id: behavior.args[3],
                    skill_id: context.active_skill_id,
                },
            ))]
        })
    }
}

pub(super) struct ChangeHandler;

impl BehaviorHandler for ChangeHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        // Mode 1 shifts the bar; mode 0 sets it (14-4's 决斗 119401201 resets bar 12 to 100 after
        // every settlement with `100016#0#100#12`).
        matches!(
            behavior.args.as_slice(),
            [1, delta, progress_id] if *delta != 0 && *progress_id > 0
        ) || matches!(
            behavior.args.as_slice(),
            [0, value, progress_id] if *value >= 0 && *progress_id > 0
        )
    }

    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::FightProgressValue(
                FightProgressValueCommand {
                    origin: super::command_origin(behavior).expect("registered behavior"),
                    delta: behavior.args[1],
                    absolute: behavior.args[0] == 0,
                    progress_id: behavior.args[2],
                },
            ))]
        })
    }
}
