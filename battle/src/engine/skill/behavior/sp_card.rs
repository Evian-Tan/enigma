//! 60006 AddSpCard: a special card for the side the behavior targets.

use crate::engine::{
    fight::rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID, Side},
    manager::card::{CardAddSpCard, CardCommand},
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

/// `[skill]`, the only form in the data. Evidenced by 11-5 野菊花 (official capture of
/// 2026-12-15): each round its player-side rule 530000436 gives the player one 「寻找掩护」
/// (530000435) and its enemy-side rule 530000433 announces one on its own side.
fn card_skill(behavior: &ParsedBehavior) -> Option<i32> {
    match behavior.args.as_slice() {
        [skill_id] if *skill_id > 0 => Some(*skill_id),
        _ => None,
    }
}

pub(super) fn supports_arguments(behavior: &ParsedBehavior) -> bool {
    card_skill(behavior).is_some()
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let skill_id = card_skill(behavior)?;
        let team_type = match context.target_uid {
            ATTACKER_SIDE_UID => Side::Attacker.team_type(),
            DEFENDER_SIDE_UID => Side::Defender.team_type(),
            uid => context.pool.team_type(uid)?,
        };
        Some(vec![RuleOp::Command(BattleCommand::Card(CardCommand::AddSpCard(
            CardAddSpCard {
                origin: super::command_origin(behavior)?,
                target_uid: context.target_uid,
                skill_id,
                team_type,
            },
        )))])
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: card_skill(behavior).into_iter().collect(),
            buffs: Vec::new(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
