use super::*;

/// Opponents of the acting enemy `-1` are the attacker team given here.
fn pool_with_players(players: Vec<FightEntityInfo>) -> TargetPool {
    TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: players,
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    })
}

#[test]
fn leftmost_targets_keep_the_exact_slot_while_it_is_fielded() {
    let pool = pool_with_players(vec![entity_at(11, 1), entity_at(12, 2), entity_at(13, 3)]);
    let mut determinism = RoundDeterminism::default();

    for code in [222, 226] {
        assert_eq!(resolve_code(code, -1, &pool, &mut determinism), vec![11], "code {code}");
    }
}

#[test]
fn leftmost_targets_carry_over_when_slot_one_was_never_deployed() {
    let pool = pool_with_players(vec![entity_at(12, 2), entity_at(13, 3)]);
    let mut determinism = RoundDeterminism::default();

    for code in [222, 226] {
        assert_eq!(resolve_code(code, -1, &pool, &mut determinism), vec![12], "code {code}");
    }
}

#[test]
fn leftmost_targets_skip_a_fallen_unit_in_slot_one() {
    let pool = pool_with_players(vec![
        entity_stats(11, 1, 0, 100, 0),
        entity_stats(12, 2, 0, 100, 0),
        entity_at(13, 3),
        entity_at(14, 4),
    ]);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(resolve_code(222, -1, &pool, &mut determinism), vec![13]);
}

#[test]
fn slot_four_target_carries_over_to_the_nearest_fielded_slot() {
    let pool = pool_with_players(vec![entity_at(11, 1), entity_at(12, 2)]);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(resolve_code(229, -1, &pool, &mut determinism), vec![12]);
}

#[test]
fn equally_near_slots_prefer_the_left_one() {
    // Slot 2 is empty: slots 1 and 3 are both one step away, the left one wins.
    let pool = pool_with_players(vec![entity_at(11, 1), entity_at(13, 3)]);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(resolve_code(223, -1, &pool, &mut determinism), vec![11]);
}

#[test]
fn position_targets_resolve_to_nobody_without_fielded_opponents() {
    let pool = pool_with_players(vec![entity_stats(11, 1, 0, 100, 0)]);
    let mut determinism = RoundDeterminism::default();

    assert!(resolve_code(226, -1, &pool, &mut determinism).is_empty());
}
