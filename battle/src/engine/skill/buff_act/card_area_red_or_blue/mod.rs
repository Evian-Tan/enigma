//! 强梁既出 (act 896 "CardAreaRedOrBlue", from 梁月's ultimate). While the buff is up, the
//! owner team's incantation area is split into zones. Arguments: zone size N, rank bonus,
//! duration bonus, then the buff-type categories the duration bonus covers
//! ("896#4#1#1#1,2,3,5,6", destiny versions add 10).
//!
//! From the official capture of 2026-12-12:
//! - every played card is stamped with its zone in `area_red_or_blue`: 1 for the leftmost N
//!   cards (安众), 2 for the rightmost N (宣威), 3 for both; hand lists keep 0 and the client
//!   draws the zones itself;
//! - when the action queue is submitted the buff emits ToCardAreaRedOrBlue (304) once, then
//!   ranks up every right/overlap card of the team, or reports a rank failure (224) for cards
//!   already at their top rank;
//! - left/overlap cards add the duration bonus to the statuses of the listed categories they
//!   apply (除厄 granted for 2 rounds instead of 1).

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
        card::{CardCommand, QueuedCardRankChange},
    },
    skill::{
        action::SkillExecutionMode,
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetContext,
    },
};

pub const LEFT: i32 = 1;
pub const RIGHT: i32 = 2;
pub const BOTH: i32 = 3;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [size, rank, duration, ..] if *size >= 0 && *rank >= 0 && *duration >= 0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardAreaRule {
    pub owner_uid: i64,
    pub size: usize,
    pub rank_bonus: i32,
    pub duration_bonus: i32,
    pub statuses: Vec<i32>,
}

impl CardAreaRule {
    pub fn from_args(owner_uid: i64, args: &[i32]) -> Option<Self> {
        let [size, rank_bonus, duration_bonus, statuses @ ..] = args else {
            return None;
        };
        Some(Self {
            owner_uid,
            size: usize::try_from(*size).ok()?,
            rank_bonus: *rank_bonus,
            duration_bonus: *duration_bonus,
            statuses: statuses.to_vec(),
        })
    }

    /// Extra rounds for a status of buff-type `category` applied by a card in `zone`.
    pub fn duration_bonus_for(&self, zone: i32, category: i32) -> i32 {
        if matches!(zone, LEFT | BOTH) && self.statuses.contains(&category) {
            self.duration_bonus
        } else {
            0
        }
    }
}

/// The zone of the card at `index` of a hand of `len` cards: 1 left, 2 right, 3 both, else 0.
///
/// The hand runs from the right of the screen: index 0 is the rightmost card. In the captured
/// round the first two cards played were the 12th and 11th of twelve (client indices 12 and
/// 11) and both were stamped left; the next ones, client indices 2 and 3, were stamped right.
pub fn zone(index: usize, len: usize, size: usize) -> i32 {
    if size == 0 || index >= len {
        return 0;
    }
    let right = index < size;
    let left = index >= len.saturating_sub(size);
    match (left, right) {
        (true, true) => BOTH,
        (true, false) => LEFT,
        (false, true) => RIGHT,
        (false, false) => 0,
    }
}

/// The zone rule of a 强梁既出 active on `team`, if any.
pub fn active(managers: &BattleManagers, team: i32) -> Option<CardAreaRule> {
    let act = managers
        .buff
        .team_buff_act(team, BuffActKind::CardAreaRedOrBlue)?;
    CardAreaRule::from_args(act.owner_uid, &act.args).filter(|rule| rule.size > 0)
}

/// The left-zone bonus on the statuses a played card applies, carried by the grants themselves.
///
/// Official capture of 2026-12-14 (1554, 10 rounds): the status comes in one BUFFADD that already
/// has the longer duration, whatever path grants it — 慷慨之歌 and 热忱之歌 (shared crit grants),
/// 心理慰藉 (60039), 固有习性's on-hit 受创减免降低 on the enemy (overlap card: 2 rounds instead of
/// 1), a new 3-round 傩舞 group. Older instances of the same buff keep their time, and a status
/// with no duration (坚固) stays without one.
pub fn apply_duration_bonus(
    managers: &BattleManagers,
    source_team: i32,
    context: &TargetContext,
    ops: &mut [RuleOp],
) {
    let active_card = matches!(
        context.active_skill_mode,
        SkillExecutionMode::Active | SkillExecutionMode::DirectBig
    ) && context.direct_skill_body
        && (context.extra_skill_kind == 0 || context.played_card_extra)
        && context.active_card_index > 0;
    if !active_card || ops.is_empty() {
        return;
    }
    let Some(area) = managers
        .card
        .played()
        .iter()
        .find(|played| played.card_index == context.active_card_index)
        .and_then(|played| played.card.area_red_or_blue)
    else {
        return;
    };
    if !matches!(area, LEFT | BOTH) {
        return;
    }
    let Some(rule) = active(managers, source_team) else {
        return;
    };
    for op in ops {
        for_each_grant_mut(op, &mut |grant| {
            let bonus = buff_category(grant.buff_id)
                .map_or(0, |category| rule.duration_bonus_for(area, category));
            grant.extra_rounds = grant.extra_rounds.saturating_add(bonus);
        });
    }
}

/// The buff-type category (skill_bufftype.type) of a buff: 1 stats up, 2 stats down, 3 counter,
/// 5 positive status, 6 negative status, 10 force field, ...
fn buff_category(buff_id: i32) -> Option<i32> {
    let game = config::configs::get();
    let buff = game.skill_buff.get(buff_id)?;
    let type_id = if buff.type_id == 0 { buff.id } else { buff.type_id };
    Some(game.skill_bufftype.get(type_id)?.r#type)
}

fn for_each_grant_mut(op: &mut RuleOp, apply: &mut impl FnMut(&mut BuffGrant)) {
    fn command(command: &mut BuffCommand, apply: &mut impl FnMut(&mut BuffGrant)) {
        match command {
            BuffCommand::Grant(grant)
            | BuffCommand::GrantOnDeath(grant)
            | BuffCommand::GrantUsingChildUid(grant) => apply(grant),
            BuffCommand::GrantRelated(related) => apply(&mut related.grant),
            BuffCommand::GrantSourceRelative(stateful) => apply(&mut stateful.grant),
            BuffCommand::GrantSharedAttribute(shared) => apply(&mut shared.grant),
            _ => {}
        }
    }
    match op {
        RuleOp::Command(BattleCommand::Buff(buff)) => command(buff, apply),
        RuleOp::Command(BattleCommand::BuffBatch(batch)) => {
            for buff in batch {
                command(buff, apply);
            }
        }
        _ => {}
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    // On submission, so the zone rank-ups land before passives that rank queued cards up
    // (洛伦兹蝴蝶's came after them in the capture).
    let BattleEvent::ActionQueueSubmitted {
        team, action_count, ..
    } = event
    else {
        return None;
    };
    let rule = CardAreaRule::from_args(subscriber.owner_uid, &subscriber.args)?;
    if *team != subscriber.team_type || rule.size == 0 || *action_count == 0 {
        return Some(Vec::new());
    }
    // The 304 lists the queued cards with their zones (official capture of 2026-12-14).
    let mut ops = vec![RuleOp::Command(BattleCommand::Card(
        CardCommand::ReportQueuedAreas {
            origin: super::command_origin(subscriber)?,
        },
    ))];
    if rule.rank_bonus > 0 {
        let changes: Vec<_> = managers
            .card
            .played()
            .iter()
            .filter(|played| matches!(played.card.area_red_or_blue, Some(RIGHT | BOTH)))
            .map(|played| QueuedCardRankChange {
                card_index: played.card_index,
                levels: rule.rank_bonus,
            })
            .collect();
        if !changes.is_empty() {
            ops.push(RuleOp::Command(BattleCommand::Card(
                CardCommand::ChangeQueuedRanks {
                    origin: super::command_origin(subscriber)?,
                    changes,
                },
            )));
        }
    }
    Some(ops)
}

#[cfg(test)]
mod tests;
