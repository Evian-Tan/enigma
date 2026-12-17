//! 60194 ColdSaturdayFIxBuff `total#nest#scale#card...` (冷周六's 问题之蛇).
//!
//! At round start the owner's 蛇巢 (`nest`) is set so that 蛇巢, the 石棉鳞片
//! (`scale`) layers on the field and the listed 嘶嘶！ cards in hand add up to
//! `total`. The first round start has neither scales nor cards, which is the
//! opening "战斗开始时获得8层【蛇巢】".
//!
//! A card counts as the rank-1 copies it was merged from: the n-th listed card
//! (rank n) is worth 2^(n-1), the scales it would apply (1, 2 and 4). Officially
//! a rank-2 嘶嘶！ in hand keeps 蛇巢 at 6 with no scale out (capture of
//! 2026-12-13 01:32, the round after 无始无终者 dealt two copies that merged).

use std::cmp::Ordering;

use crate::engine::{
    manager::buff::{BuffCommand, BuffConsume, BuffGrant, BuffSelector, DepletedBuff},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

pub fn supports_arguments(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [total, nest, scale, cards @ ..]
        if *total > 0 && *nest > 0 && *scale > 0 && !cards.is_empty() && cards.iter().all(|card| *card > 0))
}

/// How many 蛇巢 layers the owner should hold.
pub(crate) fn wanted_nest(total: i32, scales_on_field: i32, cards_in_hand: i32) -> i32 {
    (total - scales_on_field - cards_in_hand).clamp(0, total)
}

/// What one listed 嘶嘶！ card counts for: 1, 2 and 4 for ranks 1 to 3.
pub(crate) fn card_worth(cards: &[i32], skill_id: i32) -> Option<i32> {
    let rank = cards.iter().position(|card| *card == skill_id)?;
    1_i32.checked_shl(u32::try_from(rank).ok()?)
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [total, nest, scale, cards @ ..] = behavior.args.as_slice() else {
            return None;
        };
        let owner_uid = context.source_uid;
        let managers = context.managers;
        let scales = context
            .pool
            .active_entities()
            .map(|entity| managers.buff.buff_type_amount(entity.uid, *scale))
            .sum::<i32>();
        let in_hand = managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card_worth(cards, card.skill_id?))
            .sum::<i32>();
        let wanted = wanted_nest(*total, scales, in_hand);
        let current = managers.buff.buff_type_amount(owner_uid, *nest);
        let origin = super::command_origin(behavior)?;
        Some(match wanted.cmp(&current) {
            Ordering::Equal => Vec::new(),
            Ordering::Greater => vec![RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
                BuffGrant {
                    origin,
                    source_uid: owner_uid,
                    target_uid: owner_uid,
                    buff_id: *nest,
                    amount: Some(wanted - current),
                    occurrences: 1,
                    child_uid_reservations: 0,
                    extra_rounds: 0,
                },
            )))],
            Ordering::Less => vec![RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(
                BuffConsume {
                    origin,
                    target_uid: owner_uid,
                    selector: BuffSelector::TypeId(*nest),
                    amount: current - wanted,
                    depleted: DepletedBuff::Remove,
                },
            )))],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{card_worth, wanted_nest};

    #[test]
    fn nest_fills_up_to_the_total() {
        assert_eq!(wanted_nest(8, 0, 0), 8);
        // Round 2 of the captured fight: one scale left out and two cards in hand.
        assert_eq!(wanted_nest(8, 1, 2), 5);
        assert_eq!(wanted_nest(8, 7, 4), 0);
    }

    #[test]
    fn a_merged_card_counts_as_the_copies_it_holds() {
        // 60194#8#31160099#31160100#31160101#31160102#31160103
        let cards = [31160101, 31160102, 31160103];
        assert_eq!(card_worth(&cards, 31160101), Some(1));
        assert_eq!(card_worth(&cards, 31160102), Some(2));
        assert_eq!(card_worth(&cards, 31160103), Some(4));
        assert_eq!(card_worth(&cards, 31160111), None);
        // 0132 capture: 6 蛇巢, no scale out and a rank-2 嘶嘶！ keep the nest at 6.
        assert_eq!(wanted_nest(8, 0, card_worth(&cards, 31160102).unwrap()), 6);
    }
}
