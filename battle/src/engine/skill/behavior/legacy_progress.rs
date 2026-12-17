use crate::engine::{
    manager::fight_progress::{
        LegacyProgressAdd, LegacyProgressClear, LegacyProgressConsume, LegacyProgressInit,
    },
    mechanic::bloodtithe::progress,
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        behavior::{
            BehaviorOpContext,
            registry::{BehaviorConfigError, BehaviorHandler},
        },
        condition::{ParsedCondition, ParsedConditionKind, lifecycle::LifecycleMode},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) struct ChangeHandler;

enum Change {
    Add(i32),
    /// Lowers the bar: 12-22 「支援全局」 104331023 "60107#0#-3" ("降低【战线】进度条30%"); official
    /// 1642 (2026-12-15) shows 251 −3 of max 10 after its hit, 5 → 2 and later 4 → 1.
    Lower(i32),
    Clear,
}

fn change(behavior: &ParsedBehavior) -> Option<Change> {
    match (behavior.raw_arity, behavior.args.as_slice()) {
        (2, [0, amount]) if *amount > 0 => Some(Change::Add(*amount)),
        (2, [0, amount]) if *amount < 0 => Some(Change::Lower(amount.saturating_neg())),
        (2, [1, 0]) => Some(Change::Clear),
        _ => None,
    }
}

impl BehaviorHandler for ChangeHandler {
    const VALIDATES_ARGUMENTS: bool = true;
    const COMPLETED_ACTION_ACTOR_ONLY: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        change(behavior).is_some()
    }

    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 2 && matches!(behavior.args.as_slice(), [0, 0])
    }

    fn validate_slot(slot: &SkillEffectSlot, condition: &str) -> Result<(), BehaviorConfigError> {
        let condition = condition.trim();
        if !condition.is_empty()
            && condition
                .split(['#', '&', '|'])
                .any(|part| part.trim().is_empty())
        {
            return Err(BehaviorConfigError::MalformedCondition);
        }
        let source_only = !slot.target_from_condition
            && [&slot.condition_target, &slot.target]
                .into_iter()
                .all(|target| target.code == SOURCE_TARGET_CODE && target.raw.is_empty());
        let supported = match change(&slot.behavior) {
            // A skill's own change after its hit: 12-22's 104332231 (+2, "增加20%【战线】进度条")
            // and 「支援全局」 104331023 (−3); official 1642 shows both as 251 in the cast's step.
            Some(Change::Add(_) | Change::Lower(_))
                if matches!(
                    slot.conditions.as_slice(),
                    [condition] if crate::engine::skill::condition::registry::AFTER_HIT_KEY
                        .matches(condition.opcode, &condition.type_name)
                ) =>
            {
                true
            }
            Some(Change::Add(_)) => {
                matches!(
                    slot.conditions.as_slice(),
                    [condition] if crate::engine::skill::condition::registry::ENTITY_DEAD_KEY
                        .matches(condition.opcode, &condition.type_name)
                        && condition.kind == ParsedConditionKind::EntityDead
                ) || on_completed_action(&slot.conditions)
                    || matches!(
                        slot.conditions.as_slice(),
                        [condition] if crate::engine::skill::condition::registry::OWNER_CONDUIT_CURRENT_COST_KEY
                            .matches(condition.opcode, &condition.type_name)
                            && matches!(condition.kind, ParsedConditionKind::PerConduitCurrentCost { .. })
                    )
                    || progress::matches(slot)
                    || matches!(
                        slot.conditions.as_slice(),
                        [condition] if crate::engine::skill::condition::registry::ROUND_INTERVAL_KEY
                            .matches(condition.opcode, &condition.type_name)
                            && matches!(condition.kind, ParsedConditionKind::RoundInterval { .. })
                    )
            }
            Some(Change::Lower(_)) => false,
            Some(Change::Clear) => matches!(
                slot.conditions.as_slice(),
                [condition] if condition.raw_args.len() == 1
                    && matches!(&condition.kind, ParsedConditionKind::BuffExpired(ids) if ids.len() == 1)
            ),
            None => false,
        };
        if source_only && supported {
            Ok(())
        } else {
            Err(BehaviorConfigError::Unsupported)
        }
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        if progress::matches(slot) {
            return progress::rule_ops(context, &slot.behavior);
        }
        Self::emit_ops(context, &slot.behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        let command = match change(behavior)? {
            Change::Add(amount) => BattleCommand::LegacyProgressAdd(LegacyProgressAdd {
                origin,
                amount: amount.saturating_mul(context.transfer_count),
            }),
            Change::Lower(amount) => BattleCommand::LegacyProgressAdd(LegacyProgressAdd {
                origin,
                amount: amount.saturating_mul(context.transfer_count).saturating_neg(),
            }),
            Change::Clear => BattleCommand::LegacyProgressClear(LegacyProgressClear { origin }),
        };
        Some(vec![RuleOp::Command(command)])
    }
}

fn on_completed_action(conditions: &[ParsedCondition]) -> bool {
    let [trigger, filters @ ..] = conditions else {
        return false;
    };
    use crate::engine::skill::condition::registry::{
        ACTIVE_ALLY_USE_SKILL_KEY, ALLY_HURT_SKILL_KEY, COMPLETED_ATTACK_TYPE_KEY,
    };
    if !ACTIVE_ALLY_USE_SKILL_KEY.matches(trigger.opcode, &trigger.type_name)
        || trigger.raw_args.len() != 1
        || trigger.kind != (ParsedConditionKind::ActiveAllyUseSkill { slot: 0 })
    {
        return false;
    }
    match filters {
        [] => true,
        [damage, kind] => {
            ALLY_HURT_SKILL_KEY.matches(damage.opcode, &damage.type_name)
                && damage.kind == ParsedConditionKind::UseHurtSkill
                && COMPLETED_ATTACK_TYPE_KEY.matches(kind.opcode, &kind.type_name)
                && kind.kind == ParsedConditionKind::DamageTargetCountKind(2)
        }
        _ => false,
    }
}

/// `ProgressUseSkill#skill`: when the legacy bar is full, empty it and cast `skill` from the
/// rule's owner at the slot's target. Official 寒气弥漫 captures (10-4 / 10-6 / 10-13 / 10-22)
/// show the spend and the nested cast inside the rule skill's step, at the round-start
/// `ProgressFull` check.
pub(super) struct UseSkillHandler;

fn use_skill_id(behavior: &ParsedBehavior) -> Option<i32> {
    match (behavior.raw_arity, behavior.args.as_slice()) {
        (1, [skill_id]) if *skill_id > 0 => Some(*skill_id),
        _ => None,
    }
}

impl BehaviorHandler for UseSkillHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        use_skill_id(behavior).is_some()
    }

    fn validate_slot(slot: &SkillEffectSlot, _: &str) -> Result<(), BehaviorConfigError> {
        // Only the lone ProgressFull trigger has capture evidence; combined gates stay unsupported.
        match slot.conditions.as_slice() {
            [condition] if condition.kind == ParsedConditionKind::LegacyProgressFull => Ok(()),
            _ => Err(BehaviorConfigError::Unsupported),
        }
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: use_skill_id(behavior).into_iter().collect(),
            ..RuleReferences::default()
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let skill_id = use_skill_id(behavior)?;
        if !context.managers.fight_progress.legacy_is_full() {
            return Some(Vec::new());
        }
        let origin = super::command_origin(behavior)?;
        let target = context.target_uid;
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: context.source_uid,
            skill_id,
        }
        .into();
        invocation.target = SkillTarget::Explicit(target);
        invocation.frame_target = Some(target);
        Some(vec![
            RuleOp::Command(BattleCommand::LegacyProgressConsume(LegacyProgressConsume {
                origin,
                target_uid: target,
            })),
            RuleOp::Skill(invocation),
        ])
    }
}

pub(super) struct InitializeHandler;

impl BehaviorHandler for InitializeHandler {
    const VALIDATES_ARGUMENTS: bool = true;
    const SETUP_ONLY: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        (behavior.raw_arity == 3
            && matches!(
                behavior.args.as_slice(),
                [initial, max, show_id] if *max > 0
                    && (0..=*max).contains(initial)
                    && *show_id > 0
            ))
            // 12-22 【战线】 `60106#5#10`: the official opening writes max 10, show id 0, then +5.
            || (behavior.raw_arity == 2
                && matches!(
                    behavior.args.as_slice(),
                    [initial, max] if *max > 0 && (0..=*max).contains(initial)
                ))
    }

    fn validate_slot(slot: &SkillEffectSlot, raw: &str) -> Result<(), BehaviorConfigError> {
        let opening = matches!(
            (raw.trim(), slot.conditions.as_slice()),
            ("5", [condition])
                if condition.kind == ParsedConditionKind::Lifecycle(LifecycleMode::EnterFight)
        ) || matches!(
            (raw.trim(), slot.conditions.as_slice()),
            ("5021", [condition])
                if condition.kind == ParsedConditionKind::Lifecycle(LifecycleMode::BattleStart)
        );
        let source_only = !slot.target_from_condition
            && [&slot.condition_target, &slot.target]
                .into_iter()
                .all(|target| target.code == SOURCE_TARGET_CODE && target.raw.is_empty());
        if opening && source_only {
            Ok(())
        } else {
            Err(BehaviorConfigError::Unsupported)
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (initial, max, show_id) = match *behavior.args.as_slice() {
            [initial, max, show_id] => (initial, max, show_id),
            [initial, max] => (initial, max, 0),
            _ => return None,
        };
        Some(vec![RuleOp::Command(BattleCommand::LegacyProgressInit(
            LegacyProgressInit {
                origin: super::command_origin(behavior)?,
                initial,
                max,
                show_id,
                skill_id: context.active_skill_id,
            },
        ))])
    }
}

#[cfg(test)]
mod tests;
