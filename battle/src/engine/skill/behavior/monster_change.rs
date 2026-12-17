use crate::engine::{
    manager::entity::{EntityCommand, EntityOperation},
    mechanic::monster_change::{MonsterChangeCommand, TransformCleanup},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    transform_args(behavior).is_some()
}

/// `model#restore_permille#reset_state`, and the chapter-13 bosses' `model#1000#0|1#1000` (13-6,
/// 13-21 and hard 13-4; all 11 four-argument rows end in 1000). Officially 13-6's boss turns
/// into 117374042 at full HP (39616/39616) with no buffs (capture 2244, round 5), which is the
/// three-argument meaning; the trailing 1000 changes nothing seen there.
fn transform_args(behavior: &ParsedBehavior) -> Option<(i32, i32, i32)> {
    match behavior.args.as_slice() {
        [model_id, parameter1, parameter2] | [model_id, parameter1, parameter2 @ (0 | 1), 1000]
            if *model_id > 0 =>
        {
            Some((*model_id, *parameter1, *parameter2))
        }
        _ => None,
    }
}

pub(super) fn supports_clear_self_card(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 3
        && matches!(behavior.args.as_slice(), [model_id, 0 | 1000, 0] if *model_id > 0)
}

impl BehaviorHandler for Handler {
    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        if behavior.spec.kind != BehaviorKind::MonsterChangeClearSelfCard {
            return false;
        }
        match (behavior.raw_arity, behavior.args.as_slice()) {
            (3, [model_id, 0..=1000, 0 | 1]) => {
                *model_id > 0 && !supports_clear_self_card(behavior)
            }
            (5, [model_id, 0..=1000, 0 | 1, _, _]) => *model_id > 0,
            _ => false,
        }
    }

    fn references(behavior: &ParsedBehavior) -> crate::engine::skill::rule::RuleReferences {
        crate::engine::skill::rule::RuleReferences {
            models: behavior.arg(0).into_iter().collect(),
            ..Default::default()
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (model_id, parameter1, parameter2) = match behavior.spec.kind {
            BehaviorKind::MonsterChangeClearSelfCard => {
                let [model_id, parameter1, parameter2] = behavior.args.as_slice() else {
                    return None;
                };
                (*model_id, *parameter1, *parameter2)
            }
            _ => transform_args(behavior)?,
        };
        (model_id > 0).then(|| {
            vec![RuleOp::Command(BattleCommand::MonsterChange(
                MonsterChangeCommand {
                    cleanup: match behavior.spec.kind {
                        BehaviorKind::MonsterChangeClearSelfCard => {
                            TransformCleanup::ClearSelfCards
                        }
                        _ => TransformCleanup::OnStateReset,
                    },
                    entity: EntityCommand {
                        origin: super::command_origin(behavior).expect("registered behavior"),
                        source_uid: context.source_uid,
                        target_uid: context.target_uid,
                        operation: EntityOperation::Transform {
                            model_id,
                            parameters: [parameter1, parameter2],
                        },
                    },
                },
            ))]
        })
    }
}

#[cfg(test)]
mod tests;
