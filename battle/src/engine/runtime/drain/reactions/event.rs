use super::*;

pub(in crate::engine::runtime::drain) struct ReactionAccess<'a> {
    pub pool: &'a TargetPool,
    pub managers: &'a BattleManagers,
    pub catalog: &'a SkillEffectCatalog,
    pub determinism: &'a mut RoundDeterminism,
}

#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct EventFrame<'a> {
    pub parent_path: &'a [usize],
    pub reuse_path: &'a [usize],
    pub action_path: Option<&'a [usize]>,
    pub entry_halo_scope: Option<&'a [usize]>,
    pub current_skill: Option<(i64, i32, Option<i64>)>,
}

#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct ReactionSelection<'a> {
    pub include_attack_consumption: bool,
    pub execute_unscoped_after_action: bool,
    pub publication_phase: crate::engine::event::subscription::PublicationPhase,
    pub owner_uids: Option<&'a [i64]>,
    pub lane: Option<ReactionLane>,
}

const ULTIMATE_AVAILABILITY_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "UltimateAvailability"),
};

pub(super) fn queued_entity_entry_followups(
    event: &BattleEvent,
    entry_scope: Option<&[usize]>,
    parent_path: Option<&[usize]>,
) -> Vec<QueuedOp> {
    use crate::engine::event::payload::EntityEntry;

    let BattleEvent::EntityEntered { target_uid, entry } = event else {
        return Vec::new();
    };
    let (frame_path, parent_path) = match entry_scope {
        Some(entry_scope) => (Some(entry_scope), None),
        None => (None, parent_path),
    };
    let halo = BattleCommand::Buff(BuffCommand::FanoutEntryHalos(BuffEntryHaloFanout::new(
        vec![*target_uid],
    )));
    let array = (*entry == EntityEntry::Summoned).then_some(BattleCommand::ArrayEntry {
        target_uid: *target_uid,
    });
    [Some(halo), array]
        .into_iter()
        .flatten()
        .map(|command| QueuedOp {
            op: RuleOp::Command(command),
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path: frame_path.map(<[usize]>::to_vec),
            parent_path: parent_path.map(<[usize]>::to_vec),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::EventRule),
            subscriber: None,
            caster_frame: None,
        })
        .collect()
}

fn queued_invalid_ultimate_removal(
    pool: &TargetPool,
    managers: &BattleManagers,
    event: &BattleEvent,
    reuse_path: &[usize],
) -> Option<QueuedOp> {
    let BattleEvent::ExPointChanged(change) = event else {
        return None;
    };
    let entity = pool
        .attacker_main
        .iter()
        .find(|entity| entity.uid == change.target_uid)?;
    let mechanic = crate::engine::mechanic::card::CardMechanic;
    if managers.hp.current(entity.uid) <= 0
        || mechanic.ultimate_ignores_limit(managers, entity.uid, entity.ex_skill)
    {
        return None;
    }
    let current = managers
        .card
        .hand()
        .iter()
        .find(|card| mechanic.is_dealt_ultimate(managers, card, entity))
        .cloned();
    if mechanic.ultimate_ready(managers, entity) {
        return None;
    }
    Some(QueuedOp {
        op: RuleOp::Command(BattleCommand::Card(CardCommand::SetUltimateAvailability(
            CardSetUltimateAvailability {
                origin: ULTIMATE_AVAILABILITY_ORIGIN,
                card: current?,
                available: false,
            },
        ))),
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: Some(reuse_path.to_vec()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: Some(FrameOwner::EventRule),
        subscriber: None,
        caster_frame: None,
    })
}

pub(in crate::engine::runtime::drain) fn queued_buff_act_feature_op(
    feature: crate::engine::manager::buff::ActiveBuffFeature,
    op: RuleOp,
    event: &BattleEvent,
    parent_path: &[usize],
) -> Result<QueuedOp, DrainError> {
    let key = required_buff_act_definition(feature.act_id(), &feature.act_type)?.key;
    Ok(QueuedOp {
        op,
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: None,
        parent_path: Some(parent_path.to_vec()),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: Some(FrameOwner::BuffAct {
            owner_uid: feature.owner_uid,
            source_uid: feature.source_uid,
            buff_uid: feature.buff_uid,
            buff_id: feature.buff_id,
            key,
        }),
        subscriber: Some(SubscriberContext::new(feature.owner_uid)),
        caster_frame: None,
    })
}

pub(super) fn route_skill_start_settlement(
    event: &BattleEvent,
    reuse_path: Option<&[usize]>,
    reactions: &mut [QueuedOp],
) -> Option<QueuedOp> {
    let BattleEvent::SkillEffectStarted(started) = event else {
        return None;
    };
    let origin = started.hand_settlement?;
    let reaction = reactions.iter_mut().rev().find(|queued| {
        queued
            .subscriber
            .as_ref()
            .is_some_and(|subscriber| subscriber.owner_uid == started.source_uid)
            && matches!(queued.op, RuleOp::Skill(_))
    });
    let Some(reaction) = reaction else {
        let reuse_path = reuse_path?;
        return Some(QueuedOp {
            op: RuleOp::ActionHandSettlement {
                origin,
                skip_fallen: false,
            },
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path: Some(reuse_path.to_vec()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    };
    let RuleOp::Skill(invocation) = &mut reaction.op else {
        unreachable!("actor reaction filter only selects skill invocations");
    };
    invocation.action_hand_settlement = Some(origin);
    None
}

pub(in crate::engine::runtime::drain) fn dispatch_event_groups(
    access: ReactionAccess<'_>,

    drain_state: &mut DrainState,
    event_groups: &[Vec<BattleEvent>],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,

    death_groups: Option<&[DeathEventGroup]>,
    field_transfer_owner: Option<&[usize]>,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        action_path,
        ..
    } = frame;
    let ReactionSelection {
        publication_phase,
        lane,
        ..
    } = selection;
    let mut all_events = event_groups.iter().flatten().cloned().collect::<Vec<_>>();
    drain_state.bind_shared_damage(action_path, &mut all_events);
    let settled_defeating_charges = if selection.include_attack_consumption
        && publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish
        && !matches!(lane, Some(ReactionLane::Skills))
    {
        drain_state.defeating_hit_charges.settled_in(&all_events)
    } else {
        Vec::new()
    };
    let mut state = EventBatchState {
        batch_id: drain_state.next_event_batch_id(),
        field_transfer_owner,
        paid_assist_grants: drain_state.assist_actions.grants(parent_path).to_vec(),
        settled_defeating_charges,
        ..Default::default()
    };
    let mut unscoped_reactions = super::super::state::ActionReactions::default();
    let action_open = action_path.is_some_and(|path| drain_state.action_in_progress(path));
    let action_reactions =
        action_path.map_or(&mut unscoped_reactions, |path| drain_state.reactions(path));
    state.hit_passives_pending = action_open && !action_reactions.hit_passives_released;
    let mut reactions = ReactionBatch::default();
    let mut scheduled_death_completions = Vec::<crate::engine::manager::hp::PendingDeath>::new();
    let mut event_offset = 0;
    for events in event_groups {
        let events = &all_events[event_offset..event_offset + events.len()];
        event_offset += events.len();
        let mut group = dispatch_event_batch_inner(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            events,
            &all_events,
            frame,
            selection,
            &mut state,
            action_reactions,
        )?;
        if publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish
            && lane.is_none()
            && let Some(death_groups) = death_groups
        {
            for event in events {
                let BattleEvent::EntityDied(event) = event else {
                    continue;
                };
                let Some(completion) = death_groups
                    .iter()
                    .find(|group| {
                        let death = group.death();
                        let transition = death.transition();
                        !scheduled_death_completions.contains(&death)
                            && transition.source_uid == event.source_uid
                            && transition.target_uid == event.target_uid
                    })
                    .copied()
                else {
                    continue;
                };
                scheduled_death_completions.push(completion.death());
                group
                    .after_publish
                    .push(queued_death_event_group_completion(
                        completion,
                        event,
                        action_path.unwrap_or(parent_path),
                    ));
            }
        }
        reactions.append(group);
    }
    reactions.assign_subscriber_death_groups(action_path);
    Ok(reactions)
}

#[cfg(test)]
pub(in crate::engine::runtime::drain) fn dispatch_event_batch(
    access: ReactionAccess<'_>,

    events: &[BattleEvent],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        reuse_path,
        action_path,
        current_skill,
        ..
    } = frame;
    let ReactionSelection {
        include_attack_consumption,
        execute_unscoped_after_action,
        publication_phase,
        owner_uids,
        ..
    } = selection;
    let mut events = events.to_vec();
    DrainState::default().bind_shared_damage(None, &mut events);
    let mut reactions = dispatch_event_batch_inner(
        ReactionAccess {
            pool,
            managers,
            catalog,
            determinism,
        },
        &events,
        &events,
        EventFrame {
            parent_path,
            reuse_path,
            action_path,
            entry_halo_scope: None,
            current_skill,
        },
        ReactionSelection {
            include_attack_consumption,
            execute_unscoped_after_action,
            publication_phase,
            owner_uids,
            lane: None,
        },
        &mut EventBatchState::default(),
        &mut super::super::state::ActionReactions::default(),
    )?;
    reactions.assign_subscriber_death_groups(action_path);
    Ok(reactions)
}

#[derive(Default)]
struct EventBatchState<'a> {
    batch_id: u64,
    field_transfer_owner: Option<&'a [usize]>,
    paid_assist_grants: Vec<i64>,
    queued_attack_consumption: bool,
    settled_defeating_charges: Vec<i64>,
    hit_passives_pending: bool,
    fired_once_per_batch_target:
        std::collections::HashSet<crate::engine::event::dispatcher::OncePerTargetKey>,
    fired_once_per_event_batch:
        std::collections::HashSet<crate::engine::event::dispatcher::ReactionMultiplicityKey>,
}

fn dispatch_event_batch_inner(
    access: ReactionAccess<'_>,

    events: &[BattleEvent],
    attack_events: &[BattleEvent],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,

    state: &mut EventBatchState<'_>,
    action_reactions: &mut super::super::state::ActionReactions,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        reuse_path,
        action_path,
        entry_halo_scope,
        current_skill,
    } = frame;
    let ReactionSelection {
        include_attack_consumption,
        execute_unscoped_after_action,
        publication_phase,
        owner_uids,
        lane,
    } = selection;
    let scoped_owner_uids = terminal_owner_scope(pool, managers, owner_uids);
    let owner_uids = scoped_owner_uids.as_deref();
    let current_skill_target = current_skill.and_then(|(_, _, target_uid)| target_uid);
    let after_publish =
        publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish;
    let runs_buff_acts = !matches!(lane, Some(ReactionLane::Skills));
    let attack_sources = if include_attack_consumption && after_publish && runs_buff_acts {
        ordered_hit_entities(attack_events, |hit| hit.source_uid)
    } else {
        Vec::new()
    };
    let attacked_targets = if include_attack_consumption && after_publish && runs_buff_acts {
        ordered_hit_entities(attack_events, |hit| hit.target_uid)
    } else {
        Vec::new()
    };
    let mut reactions = ReactionBatch::default();
    for event in events {
        if after_publish
            && lane.is_none()
            && owner_uids.is_none_or(|owners| {
                event
                    .target_uid()
                    .is_none_or(|target_uid| owners.contains(&target_uid))
            })
            && let Some(sync) = queued_invalid_ultimate_removal(pool, managers, event, reuse_path)
        {
            reactions.after_publish.push(sync);
        }
        if after_publish && !state.queued_attack_consumption && matches!(event, BattleEvent::Hit(_))
        {
            for source_uid in attack_sources
                .iter()
                .filter(|uid| owner_uids.is_none_or(|owners| owners.contains(uid)))
            {
                for (feature, op) in crate::engine::skill::buff_act::attack_consumption_rule_ops(
                    managers,
                    *source_uid,
                    current_skill.is_some_and(|(_, skill_id, _)| catalog.is_big_skill(skill_id)),
                ) {
                    reactions
                        .before_after_hit_observers
                        .push(queued_buff_act_feature_op(feature, op, event, parent_path)?);
                }
            }
            for target_uid in attacked_targets
                .iter()
                .filter(|uid| owner_uids.is_none_or(|owners| owners.contains(uid)))
            {
                let damage_types = attack_events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::Hit(hit) if hit.target_uid == *target_uid => {
                            pool.entity(hit.source_uid).map(|_| {
                                crate::engine::skill::buff_act::emitter_damage_type::source_type(
                                    hit.source_uid,
                                    pool,
                                    managers,
                                )
                            })
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let waves = damage_waves(attack_events, *target_uid);
                for (feature, op) in
                    crate::engine::skill::buff_act::be_attacked_consumption_rule_ops(
                        managers,
                        *target_uid,
                        &damage_types,
                        current_skill
                            .is_some_and(|(_, skill_id, _)| catalog.is_big_skill(skill_id)),
                    )
                {
                    if state.settled_defeating_charges.contains(&feature.buff_uid) {
                        continue;
                    }
                    let op = per_wave_charge(&feature, op, waves);
                    reactions.after_publish.push(queued_buff_act_feature_op(
                        feature,
                        op,
                        event,
                        parent_path,
                    )?);
                }
            }
            state.queued_attack_consumption = true;
        }
        let reentry_skill = current_skill.filter(|_| {
            matches!(
                event.kind(),
                crate::engine::event::kind::EventKind::BuffAdded
                    | crate::engine::event::kind::EventKind::BuffRejected
                    | crate::engine::event::kind::EventKind::AllyAction
            )
        });
        let mut multiplicity = crate::engine::event::dispatcher::DispatchMultiplicity {
            once_per_batch_target: &mut state.fired_once_per_batch_target,
            once_per_action_target: &mut action_reactions.buff_targets,
            once_per_event_batch: &mut state.fired_once_per_event_batch,
            once_per_action: &mut action_reactions.skills,
            event_batch_id: state.batch_id,
            action_path,
            paid_assist_grants: &state.paid_assist_grants,
        };
        let dispatched = dispatch_reactions(
            pool,
            managers,
            catalog,
            determinism,
            ReactionDispatch {
                frame: ReactionFrame {
                    event,
                    parent_path: Some(parent_path),
                    reuse_path: Some(if matches!(event, BattleEvent::FieldTransferred { .. }) {
                        state.field_transfer_owner.unwrap_or(reuse_path)
                    } else {
                        reuse_path
                    }),
                    action_path,
                    reentry_skill,
                    current_skill_target,
                },
                entry_halo_scope,
                lane,
                owner_uids,
                execute_unscoped_after_action,
                publication_phase: Some(publication_phase),
                hit_passives_pending: state.hit_passives_pending,
            },
            Some(&mut multiplicity),
        )?;
        reactions.append(dispatched);
    }
    Ok(reactions)
}

/// The damage waves one action landed on a target: its own hit, then each additional-damage
/// source in turn (纸信圈儿's field, 卡珊德拉's mark), told apart by origin, source and kind.
fn damage_waves(events: &[BattleEvent], target_uid: i64) -> i32 {
    let mut waves = Vec::new();
    for event in events {
        let BattleEvent::Hit(hit) = event else {
            continue;
        };
        let wave = (hit.origin, hit.source_uid, hit.damage_from);
        if hit.target_uid == target_uid && !waves.contains(&wave) {
            waves.push(wave);
        }
    }
    i32::try_from(waves.len()).unwrap_or(i32::MAX).max(1)
}

/// 坚固 (act 112) loses one count per damage wave, not per action: officially 纸信圈儿's hit and
/// its follow-up take two counts, 卡珊德拉's hit and two follow-ups take three (capture of
/// 2026-12-13, 岔路口), which empties the 卡邦克鲁 so it transforms on its team's next action.
fn per_wave_charge(
    feature: &crate::engine::manager::buff::ActiveBuffFeature,
    op: crate::engine::skill::rule::output::RuleOp,
    waves: i32,
) -> crate::engine::skill::rule::output::RuleOp {
    use crate::engine::manager::buff::BuffCommand;
    use crate::engine::skill::rule::output::{BattleCommand, RuleOp};
    if waves <= 1
        || crate::engine::skill::buff_act::feature_kind(feature)
            != Some(crate::engine::skill::buff_act::registry::BuffActKind::AttrOnlyCalDamageBeAttacked)
    {
        return op;
    }
    match op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(mut consume))) => {
            consume.amount = consume.amount.saturating_mul(waves);
            RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(consume)))
        }
        op => op,
    }
}

pub(in crate::engine::runtime::drain) fn ordered_hit_entities(
    events: &[BattleEvent],
    select: impl Fn(&crate::engine::event::payload::HitEvent) -> i64,
) -> Vec<i64> {
    let mut entities = Vec::new();
    for event in events {
        let BattleEvent::Hit(hit) = event else {
            continue;
        };
        let uid = select(hit);
        if !entities.contains(&uid) {
            entities.push(uid);
        }
    }
    entities
}

#[cfg(test)]
mod wave_tests {
    use super::*;
    use crate::engine::{
        event::payload::HitEvent,
        manager::{
            buff::{ActiveBuffFeature, BuffCommand, BuffConsume, BuffSelector, DepletedBuff},
            hp::HurtDamageFromType,
        },
        skill::rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    };

    fn origin(opcode: i32, name: &'static str) -> CommandOrigin {
        CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(opcode, name),
        }
    }

    fn hit(source_uid: i64, target_uid: i64, origin: CommandOrigin, from: HurtDamageFromType) -> BattleEvent {
        BattleEvent::Hit(HitEvent {
            origin,
            source_uid,
            target_uid,
            skill_id: 1,
            amount: 1,
            resolved_damage: 1,
            shield_absorbed: 0,
            career_restraint: false,
            is_crit: false,
            damage_from: from,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    }

    fn sturdiness(act_type: &str) -> ActiveBuffFeature {
        ActiveBuffFeature {
            owner_uid: -2,
            source_uid: -2,
            buff_uid: 7,
            buff_id: 302,
            amount: 5,
            team_type: 2,
            owner_alive: true,
            act_type: act_type.to_owned(),
            effect_time: 0,
            effect_condition: 0,
            raw: "112#206#250#1".to_owned(),
            values: vec![112, 206, 250, 1],
        }
    }

    fn consume(amount: i32) -> RuleOp {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(BuffConsume {
            origin: origin(112, "AttrOnlyCalDamageBeAttacked"),
            target_uid: -2,
            selector: BuffSelector::Uid(7),
            amount,
            depleted: DepletedBuff::Remove,
        })))
    }

    #[test]
    fn each_damage_wave_on_a_target_counts_once() {
        // 卡珊德拉's hit, her mark's follow-up and 纸信圈儿's field follow-up on -2; the mark's
        // follow-up also strikes -3 (official capture of 2026-12-13, 岔路口).
        let skill = origin(0, "Damage");
        let mark = origin(863, "CreateAdditionalDamage");
        let events = [
            hit(20, -2, skill, HurtDamageFromType::Skill),
            hit(20, -3, skill, HurtDamageFromType::Skill),
            hit(20, -2, mark, HurtDamageFromType::Additional),
            hit(20, -3, mark, HurtDamageFromType::Additional),
            hit(30, -2, mark, HurtDamageFromType::Additional),
        ];
        assert_eq!(damage_waves(&events, -2), 3);
        assert_eq!(damage_waves(&events, -3), 2);
        assert_eq!(damage_waves(&events, -1), 1);
    }

    #[test]
    fn sturdiness_spends_one_count_per_wave() {
        assert_eq!(
            per_wave_charge(&sturdiness("AttrOnlyCalDamageBeAttacked"), consume(1), 3),
            consume(3)
        );
        assert_eq!(
            per_wave_charge(&sturdiness("AttrOnlyCalDamageBeAttacked"), consume(1), 1),
            consume(1)
        );
        // Other charge-consuming acts keep one charge per action.
        assert_eq!(
            per_wave_charge(&sturdiness("AttrOnlyCalDamageBeAttackedType"), consume(1), 3),
            consume(1)
        );
    }
}
