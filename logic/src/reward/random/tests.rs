use super::*;
use common::drop_rates::{DropRates, SlotMode};
use rand::{SeedableRng, rngs::StdRng};

const RUNS: usize = 20_000;
/// The ten 2★ materials of the 二星格 groups (normal_mid_*).
const MID_TWO_STARS: [u32; 10] = [
    110102, 110202, 110302, 110402, 110502, 110602, 110702, 110802, 110902, 111102,
];
const FOUR_STARS: [u32; 12] = [
    110104, 110204, 110304, 110404, 110504, 111003, 110604, 110704, 111013, 110804, 110904,
    111104,
];

fn init_tables() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
}

fn count(rewards: &RewardSet, item: u32) -> i32 {
    rewards
        .items
        .iter()
        .filter(|(id, _)| *id == item)
        .map(|(_, count)| *count)
        .sum()
}

fn share(hits: usize) -> f64 {
    hits as f64 / RUNS as f64
}

#[test]
fn a_random_row_drops_at_its_label_chance() {
    init_tables();
    let rates = DropRates::default();
    let mut rng = StdRng::seed_from_u64(1);

    // Story 8-5 reward: one RANDOM row, 粗糙银锭 labelled 大概率.
    let hits = (0..RUNS)
        .filter(|_| count(&roll_random_groups(1080202, 18, &rates, &mut rng), 110402) == 1)
        .count();

    assert!((share(hits) - 0.8).abs() < 0.015, "{}", share(hits));
}

#[test]
fn a_hard_pair_gives_exactly_one_and_the_weights_shift_it() {
    init_tables();
    // Hard 8-17 reward: 盐封曼德拉 (3★, 概率) or 苦盐簇 (1★, 大概率), plus 不腐猴爪
    // (4★, 极小概率) on its own roll.
    for (dagailv_weight, expected_three_star) in [(1.0, 0.5), (2.0, 1.0 / 3.0)] {
        let mut rates = DropRates::default();
        rates.weight.dagailv = dagailv_weight;
        let mut rng = StdRng::seed_from_u64(2);
        let (mut three_stars, mut four_stars) = (0, 0);
        for _ in 0..RUNS {
            let rewards = roll_random_groups(2080902, 20, &rates, &mut rng);
            let three_star = count(&rewards, 110203);
            assert_eq!(three_star + count(&rewards, 110201), 1);
            three_stars += three_star as usize;
            four_stars += count(&rewards, 110204) as usize;
        }

        assert!(
            (share(three_stars) - expected_three_star).abs() < 0.015,
            "{}",
            share(three_stars)
        );
        assert!((share(four_stars) - 0.2).abs() < 0.012, "{}", share(four_stars));
    }
}

#[test]
fn slots_with_an_empty_row_follow_the_suffix_or_always_give() {
    init_tables();
    // Story 8-3 bonus: 额外奖励格 (no suffix, three of its four rows give something),
    // 二星格 normal_mid_6 and 一星格 normal_junior_2; its NORMAL groups are not rolled.
    let gave_two_star = |rewards: &RewardSet| {
        rewards
            .items
            .iter()
            .any(|(id, _)| MID_TWO_STARS.contains(id))
    };
    let gave_extra =
        |rewards: &RewardSet| !rewards.currencies.is_empty() || !rewards.equips.is_empty();

    let rates = DropRates::default();
    let mut rng = StdRng::seed_from_u64(3);
    let (mut two_star, mut extra) = (0, 0);
    for _ in 0..RUNS {
        let rewards = roll_random_groups(1080101, 18, &rates, &mut rng);
        assert_eq!(rewards.player_exp, 0);
        two_star += usize::from(gave_two_star(&rewards));
        extra += usize::from(gave_extra(&rewards));
    }
    assert!((share(two_star) - 0.6).abs() < 0.015, "{}", share(two_star));
    assert!((share(extra) - 0.75).abs() < 0.015, "{}", share(extra));

    let always = DropRates {
        slot_mode: SlotMode::Always,
        ..DropRates::default()
    };
    for _ in 0..1_000 {
        let rewards = roll_random_groups(1080101, 18, &always, &mut rng);
        assert!(gave_two_star(&rewards) && gave_extra(&rewards));
    }
}

#[test]
fn whole_rows_pay_normal_groups_and_pick_one_from_weight_groups() {
    init_tables();
    let rates = DropRates::default();
    let mut rng = StdRng::seed_from_u64(4);

    // 利齿子儿帝国: a WEIGHT group with a single row.
    assert_eq!(
        roll_reward_id(1001010, 0, &rates, &mut rng).currencies,
        vec![(3, 500_000)]
    );
    // 特阶秘物包裹: one of twelve 4★.
    for _ in 0..200 {
        let rewards = roll_reward_id(1001007, 0, &rates, &mut rng);
        assert!(matches!(rewards.items.as_slice(), [(id, 1)] if FOUR_STARS.contains(id)));
    }
    // Rolled whole, a stage bonus keeps its NORMAL part: base_exp is 10 × cost.
    let whole = roll_reward_id(1080101, 18, &rates, &mut rng);
    assert_eq!(whole.player_exp, 180);
    assert!(whole.currencies.contains(&(3, 1000)));
}

#[test]
fn merged_adds_up_repeated_items_and_currencies() {
    let mut rewards = RewardSet::default();
    rewards.items = vec![(110101, 1), (110201, 2), (110101, 3)];
    rewards.currencies = vec![(3, 500), (3, 500)];

    let rewards = merged(rewards);

    assert_eq!(rewards.items, vec![(110101, 4), (110201, 2)]);
    assert_eq!(rewards.currencies, vec![(3, 1000)]);
}

#[test]
fn the_group_suffix_reads_as_tenths() {
    assert_eq!(suffix_chance("normal_mid_6"), Some(0.6));
    assert_eq!(suffix_chance("mid_junior_curses_2"), Some(0.2));
    assert_eq!(suffix_chance("base_package"), None);
}
