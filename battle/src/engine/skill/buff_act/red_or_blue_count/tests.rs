use super::*;
use crate::engine::{event::kind::EventKind, skill::subscriber};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn appends_exact_color_codes_to_the_buff_owned_state() {
    assert_eq!(append(None, 897, 1, 1).as_deref(), Some("897#1"));
    assert_eq!(
        append(Some("897#1#1"), 897, 3, 1).as_deref(),
        Some("897#1#1#3")
    );
    assert!(append(Some("896#1"), 897, 2, 1).is_none());
}

#[test]
fn captured_sequence_selects_peace_and_preserves_live_totals() {
    let colors = [1, 1, 3, 2, 1, 3];
    assert_eq!(totals(&colors), (4, 8));
    assert_eq!(decimal_half(4), "2.0");
    assert_eq!(decimal_half(8), "4.0");
}

#[test]
fn captured_threshold_clears_state_marks_totals_and_casts_peace_skill() {
    crate::test_support::init_config();
    let wire = super::super::wire::find(897, "RedOrBlueCount")
        .expect("captured counter must own its wire markers");
    assert_eq!(
        wire.markers(super::super::wire::WirePhase::Add),
        &[EffectType::Redorbluecount as i32]
    );
    assert_eq!(
        wire.markers(super::super::wire::WirePhase::Refresh),
        &[EffectType::Redorbluecountchange as i32]
    );
    assert_eq!(
        wire.snapshot_reserve_str(Some("897#1#1#3")),
        Some("1#1#3".to_owned())
    );
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                team_type: Some(1),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    uid: Some(1195),
                    buff_id: Some(31100551),
                    from_uid: Some(1),
                    act_common_params: Some("897#1#1#3#2#1#3".to_owned()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = subscriber::for_active_buffs(&managers, EventKind::AllyAction)
        .into_iter()
        .find(|subscriber| subscriber.key.definition.opcode == 897)
        .expect("captured counter buff must subscribe to allied actions");

    let ops = rule_ops(
        &managers,
        &subscriber,
        &BattleEvent::AllyAction(Default::default()),
    )
    .expect("captured counter state must resolve");

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetStateSnapshot(state))),
            RuleOp::EffectMarker(crate::engine::skill::rule::output::EffectMarker {
                effect_type,
                reserve_id: Some(31100563),
                reserve_str: Some(totals),
                ..
            }),
            RuleOp::Skill(invocation),
        ] if state.params.as_deref() == Some("")
            && *effect_type == EffectType::Redorbluecountexskill as i32
            && totals == "2.0#4.0"
            && invocation.plan.skill_id == 31100563
            && invocation.red_or_blue_spend == RedOrBlueSpend { justice_halves: 4, peace_halves: 8 }
    ));
}

fn counter_fight(colors: &str, shen_xing_layers: Option<i32>) -> Fight {
    let mut buffs = vec![BuffInfo {
        uid: Some(1195),
        buff_id: Some(31100551),
        from_uid: Some(1),
        act_common_params: Some(format!("897#{colors}")),
        ..Default::default()
    }];
    if let Some(layers) = shen_xing_layers {
        buffs.push(BuffInfo {
            uid: Some(1200),
            buff_id: Some(31100271),
            from_uid: Some(1),
            layer: Some(layers),
            ..Default::default()
        });
    }
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                team_type: Some(1),
                current_hp: Some(1),
                buffs,
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn counter_ops(fight: &Fight) -> Vec<RuleOp> {
    let managers = BattleManagers::seeded(fight);
    let subscriber = subscriber::for_active_buffs(&managers, EventKind::AllyAction)
        .into_iter()
        .find(|subscriber| subscriber.key.definition.opcode == 897)
        .expect("the counter buff subscribes to allied actions");
    rule_ops(
        &managers,
        &subscriber,
        &BattleEvent::AllyAction(Default::default()),
    )
    .expect("the counter state resolves")
}

// 神行 (31100271, act 898 "-1" per layer): with two layers 八灵震慴 fires at 4 points.
// Officially 2.5#1.5 fired 八灵震慴·虎 right after the ultimate granted two layers
// (2026-12-13 1915: 001080; also 001142 and 001156).
#[test]
fn shen_xing_layers_lower_the_threshold() {
    crate::test_support::init_config();
    assert!(counter_ops(&counter_fight("2#3#3#3", None))
        .iter()
        .all(|op| !matches!(op, RuleOp::Skill(_))));

    let ops = counter_ops(&counter_fight("2#3#3#3", Some(2)));
    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetStateSnapshot(_))),
            RuleOp::EffectMarker(marker),
            RuleOp::Skill(invocation),
        ] if marker.reserve_id == Some(31100561)
            && marker.reserve_str.as_deref() == Some("2.5#1.5")
            && invocation.red_or_blue_spend == RedOrBlueSpend { justice_halves: 5, peace_halves: 3 }
    ));

    // One layer (after 疾): five points are enough, four are not.
    assert!(counter_ops(&counter_fight("2#3#3#3", Some(1)))
        .iter()
        .all(|op| !matches!(op, RuleOp::Skill(_))));
    assert!(counter_ops(&counter_fight("2#3#3#3#2", Some(1)))
        .iter()
        .any(|op| matches!(op, RuleOp::Skill(invocation) if invocation.plan.skill_id == 31100561)));
}

// A 神行 grant sends REDORBLUECHANGETRIGGER; 除厄's grant carries a NONE record
// (official captures 2026-12-13 1915: 001568; 001528, 001556).
#[test]
fn shen_xing_and_protection_grants_carry_their_wire_markers() {
    use super::super::wire::{WirePhase, find};
    assert_eq!(
        find(898, "RedOrBlueChangeTrigger").expect("898 wire").markers(WirePhase::Add),
        &[EffectType::Redorbluechangetrigger as i32]
    );
    assert_eq!(
        find(899, "ProtectTargetUseSkill").expect("899 wire").markers(WirePhase::Add),
        &[EffectType::None as i32]
    );
    assert!(supports_change_trigger(&[-1]));
    assert!(!supports_change_trigger(&[0]));
    assert!(!supports_change_trigger(&[]));
}
