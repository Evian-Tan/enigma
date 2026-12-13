use super::*;
use crate::engine::{
    manager::ex_point::ExPointCommand,
    skill::{action::ActionPayment, rule::output::BattleCommand},
};

pub(super) fn settle(
    invocation: &SkillInvocation,
    execution: &mut SkillExecution,
    mut completed: SkillEmissionOp,
    prepared: Option<SkillEmissionOp>,
) -> Vec<SkillEmissionOp> {
    let Some(payment) = execution.take_payment() else {
        return std::iter::once(completed).chain(prepared).collect();
    };
    let mut ops: Vec<_> = prepared.into_iter().collect();
    execution.record_payment(&payment);
    let ActionPayment {
        cost,
        composition: rewards,
    } = payment;
    if rewards.is_empty() {
        let RuleOp::SkillLifecycle(lifecycle) = completed.op else {
            unreachable!("a completed phase emits a skill lifecycle")
        };
        if !matches!(cost, ExPointCommand::Spend(_)) {
            completed.op = RuleOp::BeginSkillAction { lifecycle, cost };
            ops.push(completed);
            return ops;
        }
        // Officially the cast's own immediate reactions settle before the moxie
        // is spent: 冷周六's 31160143 +1 at full moxie is lost to the cap, then
        // the ultimate pays 5. So the action starts first and pays after them.
        let pay = SkillEmissionOp {
            op: RuleOp::PaySkillAction {
                action: invocation.plan,
                cost,
            },
            owner: completed.owner,
            consequence: completed.consequence,
            frame_owner: completed.frame_owner.clone(),
        };
        completed.op = RuleOp::PaidSkillStarted(lifecycle);
        ops.push(completed);
        ops.push(pay);
        return ops;
    }
    ops.extend(
        std::iter::once(RuleOp::PaySkillAction {
            action: invocation.plan,
            cost,
        })
        .chain(rewards.into_iter().map(|change| {
            RuleOp::Command(BattleCommand::ExPoint(
                crate::engine::manager::ex_point::ExPointCommand::Change(change),
            ))
        }))
        .map(|op| SkillEmissionOp {
            op,
            owner: completed.owner,
            consequence: completed.consequence,
            frame_owner: completed.frame_owner.clone(),
        }),
    );
    let RuleOp::SkillLifecycle(lifecycle) = completed.op else {
        unreachable!("a completed phase emits a skill lifecycle")
    };
    completed.op = RuleOp::PaidSkillStarted(lifecycle);
    ops.push(completed);
    ops
}
