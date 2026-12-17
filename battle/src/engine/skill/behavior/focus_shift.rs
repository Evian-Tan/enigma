//! 60230 FocusShift `focus#mark` (告死鸟's 【高温焊合】 and 【断裂点】).
//!
//! "【高温焊合】目标退场时，为生命百分比最低的敌方（优先首领目标）赋予【高温焊合】，
//! 使其获得相同层数【断裂点】": when an enemy carrying `focus` dies, the living
//! enemy with the lowest HP share, bosses first, gets `focus` and as many
//! `mark` layers as the fallen enemy carried.

use std::cmp::Ordering;

use crate::engine::{
    event::payload::BattleEvent,
    manager::buff::{BuffCommand, BuffGrant},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

pub fn supports_arguments(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [focus, mark] if *focus > 0 && *mark > 0)
}

/// One living enemy that could inherit the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Heir {
    pub uid: i64,
    pub position: i32,
    pub current_hp: i32,
    pub max_hp: i32,
    pub boss: bool,
}

/// Bosses first, then the lowest current/max HP share, then the front-most.
pub(crate) fn pick_heir(heirs: &[Heir]) -> Option<i64> {
    let any_boss = heirs.iter().any(|heir| heir.boss);
    heirs
        .iter()
        .filter(|heir| heir.current_hp > 0 && (!any_boss || heir.boss))
        .min_by(|left, right| {
            hp_share(left, right)
                .then_with(|| left.position.cmp(&right.position))
                .then_with(|| left.uid.cmp(&right.uid))
        })
        .map(|heir| heir.uid)
}

fn hp_share(left: &Heir, right: &Heir) -> Ordering {
    (i64::from(left.current_hp) * i64::from(right.max_hp.max(1)))
        .cmp(&(i64::from(right.current_hp) * i64::from(left.max_hp.max(1))))
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let &[focus, mark] = behavior.args.as_slice() else {
            return None;
        };
        let Some(BattleEvent::EntityDied(death)) = context.event else {
            return Some(Vec::new());
        };
        let managers = context.managers;
        let fallen = death.target_uid;
        if !managers.buff.has_buff_id(fallen, focus) {
            return Some(Vec::new());
        }
        let layers = managers.buff.buff_id_amount(fallen, mark);
        let source_uid = context.source_uid;
        let heirs = context
            .pool
            .field_enemies(source_uid)
            .into_iter()
            .filter(|enemy| enemy.uid != fallen)
            .map(|enemy| Heir {
                uid: enemy.uid,
                position: enemy.position,
                current_hp: managers.hp.current(enemy.uid),
                max_hp: managers.hp.max(enemy.uid),
                boss: context.pool.is_boss_enemy(enemy.uid),
            })
            .collect::<Vec<_>>();
        let Some(target_uid) = pick_heir(&heirs) else {
            return Some(Vec::new());
        };
        let origin = super::command_origin(behavior)?;
        let grant = |buff_id, amount| {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid,
                target_uid,
                buff_id,
                amount,
                occurrences: 1,
                child_uid_reservations: 0,
                extra_rounds: 0,
            })))
        };
        let mut ops = vec![grant(focus, None)];
        if layers > 0 {
            ops.push(grant(mark, Some(layers)));
        }
        Some(ops)
    }
}

#[cfg(test)]
mod tests {
    use super::{Heir, pick_heir};

    fn heir(uid: i64, position: i32, current_hp: i32, max_hp: i32, boss: bool) -> Heir {
        Heir {
            uid,
            position,
            current_hp,
            max_hp,
            boss,
        }
    }

    #[test]
    fn the_focus_goes_to_the_lowest_hp_share_boss_first() {
        // Lowest share wins among ordinary enemies.
        assert_eq!(
            pick_heir(&[heir(-2, 2, 50, 100, false), heir(-3, 3, 30, 100, false)]),
            Some(-3)
        );
        // A boss is preferred even with a higher share.
        assert_eq!(
            pick_heir(&[heir(-1, 1, 90, 100, true), heir(-3, 3, 10, 100, false)]),
            Some(-1)
        );
        // Dead enemies never inherit.
        assert_eq!(
            pick_heir(&[heir(-2, 2, 0, 100, false), heir(-3, 3, 80, 100, false)]),
            Some(-3)
        );
        assert_eq!(pick_heir(&[]), None);
    }
}
