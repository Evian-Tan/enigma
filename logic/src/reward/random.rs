//! Rolls for the random reward groups. reward.json marks each group NORMAL, RANDOM or
//! WEIGHT:
//! - a RANDOM group holds one row that drops on its own roll, at the chance of its label;
//! - a WEIGHT group gives one row picked by weight. In stage groups one row is an empty
//!   placeholder (a zero count), so those groups may give nothing.
//!
//! The guaranteed NORMAL part of a stage is still paid by parse_fixed_reward and
//! parse_bonus_with_cost; these functions add what the rolls give.

use super::parse::{collect_reward_group_row, groups, reward_count};
use super::*;
use common::drop_rates::{DropRates, SlotMode};
use config::reward_group::RewardGroup;
use rand::Rng;

/// The RANDOM and WEIGHT groups of a reward row, rolled once.
pub fn roll_random_groups<R: Rng + ?Sized>(
    reward_id: i32,
    cost: i32,
    rates: &DropRates,
    rng: &mut R,
) -> RewardSet {
    roll_reward(reward_id, cost, rates, rng, false)
}

/// Every group of a reward row: NORMAL in full, RANDOM and WEIGHT rolled once.
pub fn roll_reward_id<R: Rng + ?Sized>(
    reward_id: i32,
    cost: i32,
    rates: &DropRates,
    rng: &mut R,
) -> RewardSet {
    roll_reward(reward_id, cost, rates, rng, true)
}

/// The same rewards with repeated items and currencies added together, so a result
/// screen shows one entry per item.
pub fn merged(mut rewards: RewardSet) -> RewardSet {
    fn combine<K: Copy + PartialEq>(entries: &mut Vec<(K, i32)>) {
        let mut combined: Vec<(K, i32)> = Vec::with_capacity(entries.len());
        for (id, count) in entries.drain(..) {
            match combined.iter_mut().find(|(seen, _)| *seen == id) {
                Some((_, total)) => *total = total.saturating_add(count),
                None => combined.push((id, count)),
            }
        }
        *entries = combined;
    }

    combine(&mut rewards.items);
    combine(&mut rewards.currencies);
    rewards
}

fn roll_reward<R: Rng + ?Sized>(
    reward_id: i32,
    cost: i32,
    rates: &DropRates,
    rng: &mut R,
    include_normal: bool,
) -> RewardSet {
    let tables = config::configs::get();
    let mut rewards = RewardSet::default();
    let Some(row) = tables.reward(reward_id) else {
        return rewards;
    };
    for group_ref in groups(row).into_iter().filter(|group| !group.is_empty()) {
        let (group, mode) = group_ref.split_once(':').unwrap_or((group_ref, "NORMAL"));
        let rows = tables.reward_group(group).collect::<Vec<_>>();
        match mode {
            "NORMAL" if include_normal => {
                for row in rows {
                    collect_reward_group_row(&mut rewards, row, cost);
                }
            }
            "RANDOM" => {
                for row in rows {
                    if rng.random_bool(rates.chance(&row.label)) {
                        collect_reward_group_row(&mut rewards, row, cost);
                    }
                }
            }
            "WEIGHT" => {
                if let Some(row) = pick_weighted(group, &rows, cost, rates, rng) {
                    collect_reward_group_row(&mut rewards, row, cost);
                }
            }
            _ => {}
        }
    }
    rewards
}

fn pick_weighted<'a, R: Rng + ?Sized>(
    group: &str,
    rows: &[&'a RewardGroup],
    cost: i32,
    rates: &DropRates,
    rng: &mut R,
) -> Option<&'a RewardGroup> {
    let real = rows
        .iter()
        .copied()
        .filter(|row| reward_count(&row.count, cost) != Some(0))
        .collect::<Vec<_>>();
    if real.is_empty() {
        return None;
    }
    if real.len() < rows.len() {
        let chance = match rates.slot_mode {
            SlotMode::Always => 1.0,
            SlotMode::Suffix => {
                suffix_chance(group).unwrap_or(real.len() as f64 / rows.len() as f64)
            }
        };
        if !rng.random_bool(chance) {
            return None;
        }
    }

    let weights = real
        .iter()
        .map(|row| rates.weight(&row.label))
        .collect::<Vec<_>>();
    let total = weights.iter().sum::<f64>();
    if total <= 0.0 {
        return None;
    }
    let mut roll = rng.random_range(0.0..total);
    for (row, weight) in real.iter().copied().zip(weights) {
        if roll < weight {
            return Some(row);
        }
        roll -= weight;
    }
    real.last().copied()
}

/// "normal_mid_6" -> 0.6: the trailing number of a group with an empty row is read as
/// the chance, in tenths, that the group gives something.
fn suffix_chance(group: &str) -> Option<f64> {
    let (_, digits) = group.rsplit_once('_')?;
    let tenths = digits.parse::<u32>().ok()?;
    Some((f64::from(tenths) / 10.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests;
