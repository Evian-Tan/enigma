use crate::engine::skill::{
    action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
    buff_act::{BuffActRuleOp, registry::RuntimeContext},
    condition::extra::ExtraSkillKind,
    rule::output::RuleOp,
    target::resolve::is_random_enemy_by_rng,
};

/// 1093 步月登云 (follow-up on a random enemy) and 733 (9-13 术前准备 926000003
/// `733#426000321#1#201#0#0`: an extra action at each round start, official 0532).
pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [child, kind, target, 0, 0]
        if *child > 0
            && (*kind == ExtraSkillKind::FollowUp.id() && is_random_enemy_by_rng(*target)
                || *kind == ExtraSkillKind::ExtraAction.id() && *target > 0))
}

fn channel_kind(kind: i32) -> ExtraSkillKind {
    if kind == ExtraSkillKind::ExtraAction.id() {
        ExtraSkillKind::ExtraAction
    } else {
        ExtraSkillKind::FollowUp
    }
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [child, kind, target, ..] = subscriber.args.as_slice() else {
        return None;
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *child,
    });
    invocation.mode = SkillExecutionMode::NestedExtra;
    invocation.target = SkillTarget::LogicRule(*target);
    invocation.extra_skill_kind = Some(channel_kind(*kind));
    Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Skill(
        invocation,
    ))])
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use crate::engine::{event::kind::EventKind, manager::BattleManagers};

    #[test]
    fn a_pre_op_chant_subscribes_to_the_round_start_card_phase() {
        crate::test_support::init_config();
        let entity = |uid, buffs| FightEntityInfo {
            uid: Some(uid),
            position: Some(1),
            current_hp: Some(100),
            attr: Some(HeroAttribute {
                hp: Some(100),
                ..Default::default()
            }),
            buffs,
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, vec![])],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(
                    -1,
                    vec![BuffInfo {
                        uid: Some(1073),
                        buff_id: Some(926_000_003),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                )],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        // buff_act 733 effectTime 102, the 508 phase (official 0532: cast, then 508's +1).
        assert!(crate::engine::skill::buff_act::registry::subscribes_to_event(
            733,
            "ContinueChannel",
            102,
            EventKind::RoundStartCard
        ));
        let subscribers = crate::engine::skill::subscriber::for_active_buffs(
            &managers,
            EventKind::RoundStartCard,
        );
        assert!(
            subscribers.iter().any(|subscriber| subscriber.buff_id == 926_000_003),
            "{subscribers:?}"
        );
    }
}
