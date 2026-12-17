//! 60096 CardDeckGenerate: copies of a skill card put into a player's deck.

use sonettobuf::card_info::CardType;

use crate::engine::{
    fight::rules::Side,
    manager::card::{CardCommand, CardGenerateDeck, pool::card_for_owner},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

/// `[skill, owner, count, uses_action_point, extra]`. Only the form 8-19's enemy
/// uses is evidenced (capture of 2026-12-14 00:34): 不幸的厄运 puts 2 and its
/// first-round passive 12 【空弹壳】 into the player's deck, as unowned cards
/// (uid 0, hero 0) of card type 5 that cost an action point when played.
fn generated(behavior: &ParsedBehavior) -> Option<(i32, usize)> {
    match behavior.args.as_slice() {
        [skill_id, 0, count, 1, 0] if *skill_id > 0 && *count > 0 => {
            Some((*skill_id, usize::try_from(*count).ok()?))
        }
        _ => None,
    }
}

pub(super) fn supports_arguments(behavior: &ParsedBehavior) -> bool {
    generated(behavior).is_some()
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (skill_id, count) = generated(behavior)?;
        // The cards go to the deck of the target's side; only the player's side
        // keeps a deck.
        let team_type = context.pool.team_type(context.target_uid)?;
        if !Side::Attacker.is(team_type) {
            return None;
        }
        let mut card = card_for_owner(0, 0, skill_id)?;
        card.card_type = Some(CardType::CardDeckUseActPoint as i32);
        Some(vec![RuleOp::Command(BattleCommand::Card(
            CardCommand::GenerateDeck(CardGenerateDeck {
                origin: super::command_origin(behavior)?,
                cards: vec![card; count],
                team_type,
            }),
        ))])
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: generated(behavior)
                .map(|(skill_id, _)| skill_id)
                .into_iter()
                .collect(),
            buffs: Vec::new(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
