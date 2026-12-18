use super::{SetupFrameContainer, context_for_setup_stage};
use crate::engine::skill::{
    condition::registry::SetupFrameScope, rule::SetupStage, target::TargetContext,
};

#[test]
fn round_transition_conditions_read_the_completed_round() {
    let context = context_for_setup_stage(
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        SetupStage::RoundTransitionStart,
        1,
        true,
        false,
    );

    assert_eq!(context.current_round, 1);
    assert_eq!(
        context_for_setup_stage(context, SetupStage::RoundStart, 1, true, false).current_round,
        1
    );
    // Defender-owned 45102 intervals keep counting the completed round.
    assert_eq!(
        context_for_setup_stage(
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            SetupStage::RoundTransitionStart,
            0,
            false,
            false,
        )
        .current_round,
        1
    );
}

#[test]
fn round_transition_interval_conditions_read_the_entered_round() {
    // 45102 (priority 0): 12-22's 45102#2#2 choice is offered as round 2 begins.
    let context = context_for_setup_stage(
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        SetupStage::RoundTransitionStart,
        0,
        true,
        false,
    );

    assert_eq!(context.current_round, 2);
}

#[test]
fn our_side_rules_read_the_entered_round_at_transition_priority_one() {
    // 13-20 厄险 rule 32821010 (45104#2#2) puts 噩梦 on a hero as round 2 begins (official 2030).
    let context = context_for_setup_stage(
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        SetupStage::RoundTransitionStart,
        1,
        true,
        true,
    );

    assert_eq!(context.current_round, 2);
}

#[test]
fn round_phase_owns_entity_scope_without_changing_registry_scope() {
    assert!(!SetupFrameContainer::Standalone.owns_entity_scope(Some(SetupFrameScope::Entity), 10));
    assert!(SetupFrameContainer::Standalone.owns_entity_scope(Some(SetupFrameScope::Side), 10));
    assert!(SetupFrameContainer::RoundPhase.owns_entity_scope(Some(SetupFrameScope::Entity), 10));
}

#[test]
fn opening_round_phase_roots_entity_scope() {
    assert!(
        SetupFrameContainer::OpeningRoundPhase
            .roots_entity_scope(Some(SetupFrameScope::Entity), 10)
    );
    assert!(
        !SetupFrameContainer::OpeningRoundPhase.roots_entity_scope(Some(SetupFrameScope::Side), 10)
    );
}

#[test]
fn side_rule_owner_uses_the_setup_side_frame() {
    assert!(SetupFrameContainer::Standalone.owns_entity_scope(
        Some(SetupFrameScope::Entity),
        crate::engine::fight::rules::DEFENDER_SIDE_UID,
    ));
}
