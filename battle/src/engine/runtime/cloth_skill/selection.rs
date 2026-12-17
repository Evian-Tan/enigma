use sonettobuf::{FightStep, UseClothSkillRequest};

use crate::engine::{
    manager::card::CardStateSnapshot,
    mechanic::battle_selection,
    runtime::{
        BattleRuntime,
        change::BattleChange,
        record::{FrameItem, FrameOwner, FrameTrigger, SemanticFrame},
    },
};

impl BattleRuntime {
    /// `UseClothSkill` type 8: answers a pending 战中选项 with the option in `skill_id`.
    /// Official 12-22 replies: the card and the rewritten option state in one step, then the
    /// hand and deck count.
    pub(super) fn battle_selection(
        &mut self,
        request: &UseClothSkillRequest,
    ) -> Option<Vec<FightStep>> {
        if request.from_id.unwrap_or_default() != 0 || request.to_id.unwrap_or_default() != 0 {
            return None;
        }
        let option = request.skill_id?;
        let outcome = battle_selection::select(&mut self.managers, option)?;
        let mut items = Vec::new();
        if let Some(card) = outcome.card {
            items.push(FrameItem::Change(Box::new(BattleChange::Card(Box::new(card)))));
        }
        items.push(FrameItem::Change(Box::new(BattleChange::BuffActInfoMarker(
            outcome.marker,
        ))));
        let cards = &self.managers.card;
        let hand = CardStateSnapshot {
            hand: cards.visible_cards().cloned().collect(),
            deck_num: cards.deck_num(),
            team_type: 1,
        };
        let frames = [
            SemanticFrame {
                owner: FrameOwner::EventEffect {
                    source_uid: 0,
                    target_uid: 0,
                },
                trigger: FrameTrigger::Active,
                items,
            },
            SemanticFrame {
                owner: FrameOwner::Command,
                trigger: FrameTrigger::Active,
                items: vec![FrameItem::Change(Box::new(
                    BattleChange::CardStateSnapshot(hand),
                ))],
            },
        ];
        crate::engine::packet::timeline::project(&frames, self.wire)
            .inspect_err(|error| tracing::warn!(?error, "battle selection projection failed"))
            .ok()
    }
}
