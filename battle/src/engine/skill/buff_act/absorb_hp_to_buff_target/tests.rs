use super::*;

#[test]
fn a_hit_heals_the_mark_holder_by_its_permille_of_the_hp_taken() {
    // Official 1134 (10-4): 343 → 27, 1000 → 80, 313 → 25, 635 → 50, 1848 → 147.
    for (taken, heal) in [(343, 27), (1000, 80), (313, 25), (635, 50), (1848, 147), (0, 0)] {
        assert_eq!(heal_amount(taken, 80), heal);
    }
    assert!(supports(&[110030108, 80]));
    assert!(!supports(&[110030108]));
    assert!(!supports(&[0, 80]));
}
