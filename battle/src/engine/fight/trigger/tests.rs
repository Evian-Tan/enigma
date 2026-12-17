use super::*;
use crate::test_support::init_config;

#[test]
fn battle_nine_wave_one_resolves_its_configured_prompt() {
    init_config();
    let actions = wave_start_actions(config::configs::get(), 9_001_101, 1).unwrap();

    assert_eq!(
        crate::catalog::BattleCatalog::new(config::configs::get())
            .wave_start_actions(9_001_101, 1)
            .unwrap(),
        actions
    );

    assert_eq!(
        actions,
        vec![WaveStartAction {
            trigger_id: 330_102,
            action_id: 33_010_201,
            kind: TriggerActionKind::Prompt,
        }]
    );
}

#[test]
fn the_gamble_boss_entering_its_second_bar_summons_then_prompts() {
    init_config();
    let catalog = crate::catalog::BattleCatalog::new(config::configs::get());

    // Trigger 2220002 (battle 2811, 厄险 8-19): 281101 entering bar 2.
    assert_eq!(
        catalog.hp_segment_actions(2811, 281_101, 2).unwrap(),
        vec![
            TriggerAction {
                trigger_id: 2_220_002,
                action_id: 222_000_201,
                kind: TriggerActionKind::Summon {
                    model_id: 281_102,
                    position: 2,
                },
            },
            TriggerAction {
                trigger_id: 2_220_002,
                action_id: 222_000_202,
                kind: TriggerActionKind::Prompt,
            },
        ]
    );
    assert!(catalog.hp_segment_actions(2811, 281_101, 3).unwrap().is_empty());
    assert!(catalog.hp_segment_actions(2811, 281_102, 2).unwrap().is_empty());
    assert!(catalog.hp_segment_actions(1811, 281_101, 2).unwrap().is_empty());
    assert_eq!(
        crate::catalog::trigger_summon_models(config::configs::get(), 2811),
        vec![281_102]
    );
}

#[test]
fn an_hp_bar_trigger_that_kills_is_not_half_run() {
    init_config();
    // 162018 (battle 9013001) only kills 901300102: no captured answer yet, so it stays off.
    assert!(
        crate::catalog::BattleCatalog::new(config::configs::get())
            .hp_segment_actions(9_013_001, 901_300_101, 2)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn battle_nine_prompt_does_not_run_for_wave_two() {
    init_config();
    assert!(
        wave_start_actions(config::configs::get(), 9_001_101, 2)
            .unwrap()
            .is_empty()
    );
}
