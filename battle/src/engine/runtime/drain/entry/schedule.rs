use crate::engine::fight::versions::FightVersion;

use super::super::reactions::terminal_owner_scope;
use super::*;

pub fn run_command_group(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    operations: impl IntoIterator<Item = RuleOp>,
) -> Result<DrainResult, DrainError> {
    run_command_group_as(
        managers,
        pool,
        catalog,
        determinism,
        context,
        FrameOwner::Command,
        operations,
    )
}

pub fn run_command_group_as(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner: FrameOwner,
    operations: impl IntoIterator<Item = RuleOp>,
) -> Result<DrainResult, DrainError> {
    let mut frames = Vec::new();
    let root = push_root(&mut frames, owner, FrameTrigger::Active);
    let mut queue = operations
        .into_iter()
        .map(|op| {
            let (frame_path, parent_path) = match op {
                RuleOp::Skill(_) => (None, Some(root.clone())),
                RuleOp::CompleteCombatantSummons(_)
                | RuleOp::HpSegmentTriggers { .. }
                | RuleOp::BattleTriggerAction { .. } => {
                    unreachable!("summon completion and battle triggers are queued by the drain")
                }
                RuleOp::Command(_)
                | RuleOp::Publish(_)
                | RuleOp::SkillLifecycle(_)
                | RuleOp::ConvertAndUse { .. }
                | RuleOp::ActionHandSettlement { .. }
                | RuleOp::ImmediateReservePromotion
                | RuleOp::DeathSettlement(_)
                | RuleOp::DeathEventGroupComplete(_)
                | RuleOp::SubscriberGroupComplete
                | RuleOp::TerminalSettlement
                | RuleOp::BeginSkillAction { .. }
                | RuleOp::PaySkillAction { .. }
                | RuleOp::DebitUltimate { .. }
                | RuleOp::PayDelegatedUltimate { .. }
                | RuleOp::PaidSkillStarted(_)
                | RuleOp::BuffFeatureMarker(_)
                | RuleOp::EffectMarker(_)
                | RuleOp::CopyPreview { .. }
                | RuleOp::SceneChange { .. }
                | RuleOp::BuffActTrigger(_)
                | RuleOp::BuffActInfoMarker(_)
                | RuleOp::MarkBuffActFired { .. }
                | RuleOp::ModifyActiveSkillTargets { .. }
                | RuleOp::ExpandActiveSkillTargets { .. }
                | RuleOp::FreezeActiveSkillRates
                | RuleOp::ApplyOpeningMight { .. }
                | RuleOp::NuoDiKaHit(_) => (Some(root.clone()), None),
            };
            QueuedOp {
                op,
                trigger: SkillOpTrigger::Active,
                skill_execution: None,
                frame_path,
                parent_path,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            }
        })
        .collect::<VecDeque<_>>();
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_owned_command_group(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
) -> Result<DrainResult, DrainError> {
    run_owned_command_group_as(
        managers,
        pool,
        catalog,
        determinism,
        context,
        FrameOwner::Command,
        operations,
    )
    .map(|(result, _)| result)
}

pub(super) fn run_owned_command_group_as(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner: FrameOwner,
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
) -> Result<(DrainResult, FramePath), DrainError> {
    run_owned_command_group_as_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner,
        operations,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(super) fn run_owned_command_group_as_with_cleanup(
    battle: BattleAccess<'_>,
    owner: FrameOwner,
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<(DrainResult, FramePath), DrainError> {
    let mut frames = Vec::new();
    let root = push_root(&mut frames, owner, FrameTrigger::Active);
    let mut queue = operations
        .into_iter()
        .map(|(owner, op)| {
            let path = push_child(&mut frames, &root, owner, FrameTrigger::Active);
            QueuedOp {
                op,
                trigger: SkillOpTrigger::Active,
                skill_execution: None,
                frame_path: Some(path),
                parent_path: None,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            }
        })
        .collect::<VecDeque<_>>();
    drain_queue(battle, &mut queue, frames, cleanup_owner).map(|result| (result, root))
}

pub fn run_opening_settlement_skills_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    const SCHEDULE: &[(SetupStage, i32)] =
        &[(SetupStage::RoundStart, 1), (SetupStage::BuffGate, 0)];

    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        let owner_result = run_skill_setup_schedule(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SCHEDULE,
            Some(std::slice::from_ref(owner_uid)),
            SetupFrameContainer::OpeningRoundPhase,
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }

    let remaining = run_skill_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage: SetupStage::RoundStart,
            priority: 1,
            owner_uids: None,
            excluded_owner_uids: owner_uids,
        },
        false,
        SetupFrameContainer::OpeningRoundPhase,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    result.outcomes.extend(remaining.outcomes);
    result.events.extend(remaining.events);
    result.frames.extend(remaining.frames);
    Ok(result)
}

pub fn run_buff_act_setup_schedule_in_opening_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        owner_uids,
    )
}

pub fn run_setup_schedule_in_owner_order_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        for owner_uid in owner_uids {
            let owner_result = run_setup_schedule(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                &[(stage, priority)],
                SetupScope {
                    owner_uids: Some(std::slice::from_ref(owner_uid)),
                    frame_container: SetupFrameContainer::RoundPhase,
                    cleanup_owner: DefenderCardCleanupOwner::ScheduledRoundPhase,
                },
            )?;
            result.outcomes.extend(owner_result.outcomes);
            result.events.extend(owner_result.events);
            result.frames.extend(owner_result.frames);
        }
    }
    Ok(result)
}

pub fn run_opening_sync_setup_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    exclude_parent_late: bool,
) -> Result<DrainResult, DrainError> {
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        &[],
        &[],
        &[(SetupStage::BuffSync, 0), (SetupStage::RoundStartLate, 0)],
        if exclude_parent_late {
            SetupSkillFilter::ExcludeParent
        } else {
            SetupSkillFilter::All
        },
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_opening_parent_late_setup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        &[],
        &[],
        &[(SetupStage::RoundStartLate, 0)],
        SetupSkillFilter::ParentOnly,
        false,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_round_sync_setup_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    // Version 7: the defender side's rules (uid -99999) make their buff check at the enemy
    // round start instead (official 0042, 11-5 坐标回传).
    let defender_side = (managers.fight_version() == crate::engine::fight::versions::FightVersion::V7)
        .then_some(crate::engine::fight::rules::DEFENDER_SIDE_UID);
    // ...and so do the enemy units: 6-21H's stage props cast 术式凭依 (19104) after the enemy's
    // power clear, not at the player's round start (official 0415 R2).
    let defender_units = if defender_side.is_some() {
        pool.defender_action_owner_uids(&managers.hp)
    } else {
        Vec::new()
    };
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        defender_side.as_slice(),
        &defender_units,
        &[(SetupStage::BuffSync, 0), (SetupStage::RoundStartLate, 0)],
        SetupSkillFilter::SideRoundStart(1),
        true,
        SetupFrameContainer::RoundPhase,
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
}

fn run_sync_setup_in_owner_order(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
    also_excluded: &[i64],
    buff_sync_deferred: &[i64],
    schedule: &[(SetupStage, i32)],
    late_skill_filter: SetupSkillFilter<'_>,
    include_late_buff_acts: bool,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        for &(stage, priority) in schedule {
            let deferred = |subscriber: &crate::engine::skill::subscriber::SetupSubscriber,
                            slot: &crate::engine::skill::effect::slot::SkillEffectSlot| {
                !(buff_sync_deferred.contains(&subscriber.owner_uid) && defers_to_enemy_round(slot))
            };
            let skill_filter = if stage == SetupStage::RoundStartLate {
                late_skill_filter
            } else if stage == SetupStage::BuffSync && !buff_sync_deferred.is_empty() {
                SetupSkillFilter::Select(&deferred)
            } else {
                SetupSkillFilter::All
            };
            let owner_result = run_skill_then_buff_act_setup_stage_filtered(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                crate::engine::runtime::drain::entry::setup::SetupSelection {
                    stage,
                    priority,
                    owner_uids: Some(std::slice::from_ref(owner_uid)),
                    excluded_owner_uids: &[],
                },
                false,
                skill_filter,
                stage != SetupStage::RoundStartLate || include_late_buff_acts,
                frame_container,
                cleanup_owner,
            )?;
            result.outcomes.extend(owner_result.outcomes);
            result.events.extend(owner_result.events);
            result.frames.extend(owner_result.frames);
        }
    }

    let excluded = owner_uids
        .iter()
        .chain(also_excluded)
        .copied()
        .collect::<Vec<_>>();
    for &(stage, priority) in schedule {
        let excluded = &excluded;
        let deferred = |subscriber: &crate::engine::skill::subscriber::SetupSubscriber,
                        slot: &crate::engine::skill::effect::slot::SkillEffectSlot| {
            !(buff_sync_deferred.contains(&subscriber.owner_uid) && defers_to_enemy_round(slot))
        };
        let skill_filter = if stage == SetupStage::RoundStartLate {
            late_skill_filter
        } else if stage == SetupStage::BuffSync && !buff_sync_deferred.is_empty() {
            SetupSkillFilter::Select(&deferred)
        } else {
            SetupSkillFilter::All
        };
        let remaining = run_skill_then_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids: (stage == SetupStage::RoundStartLate).then_some([].as_slice()),
                excluded_owner_uids: excluded,
            },
            stage == SetupStage::RoundStartLate,
            skill_filter,
            stage != SetupStage::RoundStartLate || include_late_buff_acts,
            frame_container,
            cleanup_owner,
        )?;
        result.outcomes.extend(remaining.outcomes);
        result.events.extend(remaining.events);
        result.frames.extend(remaining.frames);
    }
    Ok(result)
}

pub(crate) fn run_round_start_event_setup(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
    event_schedule: &[(SetupStage, i32)],
    version: FightVersion,
) -> Result<DrainResult, DrainError> {
    match version {
        FightVersion::V6 => run_setup_schedule_in_owner_order_round_phase(
            battle.managers,
            battle.pool,
            battle.catalog,
            battle.determinism,
            battle.context,
            event_schedule,
            owner_uids,
        ),
        FightVersion::V7 => run_owner_events_then_transitions(battle, owner_uids),
    }
}

fn run_owner_events_then_transitions(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    const OWNER_SCHEDULE: &[(SetupStage, i32)] =
        &[(SetupStage::RoundStart, 1), (SetupStage::BuffGate, 0)];
    const TRANSITION_SCHEDULE: &[(SetupStage, i32)] = &[(SetupStage::RoundTransitionStart, 1)];

    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        let owner_result = run_combined_skill_then_buff_act_setup_stages(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            OWNER_SCHEDULE,
            Some(std::slice::from_ref(owner_uid)),
            SetupFrameContainer::RoundStartSettlement,
            DefenderCardCleanupOwner::ScheduledRoundPhase,
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }
    for owner_uid in owner_uids {
        let owner_result = run_setup_schedule(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            TRANSITION_SCHEDULE,
            SetupScope {
                owner_uids: Some(std::slice::from_ref(owner_uid)),
                frame_container: SetupFrameContainer::RoundPhase,
                cleanup_owner: DefenderCardCleanupOwner::ScheduledRoundPhase,
            },
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }
    Ok(result)
}

pub fn run_buff_act_setup_schedule_for_owners_in_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        Some(owner_uids),
    )
}

#[derive(Default)]
pub(in crate::engine::runtime) struct SetupScope<'a> {
    pub owner_uids: Option<&'a [i64]>,
    pub frame_container: SetupFrameContainer,
    pub cleanup_owner: DefenderCardCleanupOwner,
}

pub(in crate::engine::runtime) fn run_setup_schedule(
    battle: BattleAccess<'_>,
    schedule: &[(SetupStage, i32)],
    scope: SetupScope<'_>,
) -> Result<DrainResult, DrainError> {
    let SetupScope {
        owner_uids,
        frame_container,
        cleanup_owner,
    } = scope;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_skill_then_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
            false,
            SetupSkillFilter::All,
            true,
            frame_container,
            cleanup_owner,
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

pub(in crate::engine::runtime) fn run_skill_setup_schedule(
    battle: BattleAccess<'_>,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
    frame_container: SetupFrameContainer,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_skill_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
            false,
            frame_container,
            DefenderCardCleanupOwner::DeathAction,
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

pub(crate) fn run_round_start_buff_setup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
) -> Result<DrainResult, DrainError> {
    let owners = terminal_owner_scope(pool, managers, None);
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        owners.as_deref(),
    )
}

fn run_buff_act_setup_schedule(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

/// Version 7 enemy units answer a round-start "holds the buff" check (19104) at their own round
/// start, after the power clear: 6-21H's props cast 术式凭依 there (official 0415).
pub(crate) fn defers_to_enemy_round(slot: &crate::engine::skill::effect::slot::SkillEffectSlot) -> bool {
    slot.conditions
        .iter()
        .any(|condition| condition.opcode == 19104 && condition.type_name == "HasBuffId")
}
