use crate::engine::{
    manager::upgrade::{UpgradeCommand, UpgradeOperation},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub fn rule_op(target_uid: i64, behavior: &ParsedBehavior) -> Option<RuleOp> {
    if behavior.spec.kind != BehaviorKind::NotifyUpgradeHero {
        return None;
    }
    Some(RuleOp::Command(BattleCommand::Upgrade(UpgradeCommand {
        owner_uid: target_uid,
        operation: UpgradeOperation::Offer {
            origin: super::command_origin(behavior)?,
            upgrade_id: behavior.arg(0)?,
        },
    })))
}

pub(super) fn supports_notify_upgrade(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [upgrade_id] if *upgrade_id > 0)
        && behavior.raw_args.len() <= 1
}

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if behavior.spec.kind == BehaviorKind::NotifyUpgradeHero {
            let upgrade_id = behavior.arg(0)?;
            let entity = context.managers.entity_snapshot(context.target_uid)?;
            let selected = entity
                .enhance_info_box
                .as_ref()
                .map(|info| info.upgraded_options.as_slice())
                .unwrap_or_default();
            if !context
                .managers
                .catalog()
                .upgrade_has_available_option(upgrade_id, selected)?
            {
                return Some(Vec::new());
            }
        }
        rule_op(context.target_uid, behavior).map(|op| vec![op])
    }
}

pub(super) struct AssassinateHandler;

pub(super) struct AddMaxRoundHandler;

pub(super) struct ImmediatelyMonsterHandler;

impl BehaviorHandler for ImmediatelyMonsterHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.args.is_empty()
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::ImmediateReservePromotion(
                crate::engine::manager::battle_rule::ImmediateReservePromotionCommand {
                    team_type: context.source_team,
                },
            ))]
        })
    }
}

impl BehaviorHandler for AddMaxRoundHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(behavior.args.as_slice(), [increment, cap] if *increment > 0 && *cap > 0)
    }

    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::MaxRound(
                crate::engine::manager::battle_rule::MaxRoundCommand {
                    increment: behavior.args[0],
                    cap: behavior.args[1],
                },
            ))]
        })
    }
}

pub(super) struct AddIndicatorHandler;

impl BehaviorHandler for AddIndicatorHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(behavior.args.as_slice(), [indicator_id, _] if *indicator_id > 0)
    }

    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::Indicator(
                crate::engine::manager::indicator::IndicatorCommand {
                    indicator_id: behavior.args[0],
                    amount: behavior.args[1],
                    config_effect: behavior.spec.key.opcode,
                },
            ))]
        })
    }
}

pub(super) struct DelIndicatorHandler;

impl BehaviorHandler for DelIndicatorHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(behavior.args.as_slice(), [indicator_id] if *indicator_id > 0)
    }

    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::IndicatorClear(
                crate::engine::manager::indicator::IndicatorClearCommand {
                    indicator_id: behavior.args[0],
                    config_effect: behavior.spec.key.opcode,
                },
            ))]
        })
    }
}

impl BehaviorHandler for AssassinateHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if behavior.args.is_empty() {
            context.target.active_skill_assassinate = true;
            Some(Vec::new())
        } else {
            None
        }
    }
}

pub fn supports_extra_type(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [1 | 3])
}

pub(super) struct SetExtraTypeHandler;

impl BehaviorHandler for SetExtraTypeHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let kind = super::super::condition::extra::skill_kind_from_is_extra(behavior.arg(0)?)?;
        // A played card's 60271#1 was settled when its action started (see
        // `makes_played_card_extra`); in slot order it would read the card's own later effects.
        if !(makes_played_card_extra(behavior) && is_played_card(context.target)) {
            context.target.extra_skill_kind = kind.id();
        }
        Some(Vec::new())
    }
}

/// 60271#1 ("this action is an extra action") on an actively played card. Officially it is
/// decided before the card's effects run, and the card still counts as actively played:
/// 梁月's 狂想4 驱祟在外 ("4+ 傩舞") read the stacks before its own +1 (1950 round 3: 3 before,
/// not extra), and psychube 434211 counted those casts as both an active use (434211/434221)
/// and an extra action (434231/434241) at their SkillEffectStarted (1554, 1939: 5 casts).
/// Riposte-typed cards (60271#3: 3094, 3140) keep the slot-order reading; no capture has them.
pub(crate) fn makes_played_card_extra(behavior: &ParsedBehavior) -> bool {
    behavior.spec.kind == BehaviorKind::SetExtraType && behavior.arg(0) == Some(1)
}

pub(crate) fn is_played_card(context: &crate::engine::skill::target::TargetContext) -> bool {
    use crate::engine::skill::action::SkillExecutionMode;

    context.direct_skill_body
        && context.active_card_index > 0
        && matches!(
            context.active_skill_mode,
            SkillExecutionMode::Active | SkillExecutionMode::DirectBig
        )
}

pub(super) struct DamageRateMarkerHandler;

impl BehaviorHandler for DamageRateMarkerHandler {
    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        (behavior.args.is_empty()
            && behavior.spec.kind == BehaviorKind::IgnoreSkillConfigDamageRate)
            .then(Vec::new)
    }
}

#[cfg(test)]
mod tests;
