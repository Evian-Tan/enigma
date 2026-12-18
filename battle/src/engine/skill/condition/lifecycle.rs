use crate::engine::skill::condition::parse::{
    ParsedConditionKind, first_i32, parse_fixed, parse_i32,
};

pub fn enter_fight(_: i32, _: &str, _: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::Lifecycle(LifecycleMode::EnterFight))
}

pub fn battle_start(_: i32, _: &str, _: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::Lifecycle(LifecycleMode::BattleStart))
}

pub fn after_round(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    (args.len() == 1).then_some(())?;
    Some(ParsedConditionKind::RoundInterval {
        start_round: first_i32(args)?,
        period: 1,
    })
}

pub fn entity_dead(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty().then_some(ParsedConditionKind::EntityDead)
}

pub fn team_entity_exited(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [max_count, _unknown] = parse_fixed(args)?;
    Some(ParsedConditionKind::TeamEntityExited { max_count })
}

pub(crate) fn opposing_exit_count(
    source_uid: i64,
    managers: Option<&crate::engine::manager::BattleManagers>,
    pool: &crate::engine::skill::target::TargetPool,
    context: crate::engine::skill::target::TargetContext,
) -> i32 {
    if let Some(count) = context.team_entity_exit_count {
        return count.max(0);
    }
    // Unit tests without an active exit batch fall back to inspecting target HP in the context.
    let exited = managers.is_some_and(|managers| {
        context.runtime_target_uid != 0
            && managers.hp.current(context.runtime_target_uid) <= 0
            && pool.source_is_attacker(source_uid)
                != pool.source_is_attacker(context.runtime_target_uid)
    });
    i32::from(exited)
}

pub fn period_then_start(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    if args.len() != 2 {
        return None;
    }

    Some(ParsedConditionKind::RoundInterval {
        period: first_i32(args)?,
        start_round: parse_i32(args.get(1)?)?,
    })
}

/// `period#start`, or a bare `period` counted from round 1: 2-14's 2538 `45304#2`
/// ("周期性进入【反制】") fired at the end of round 1 and not round 2 (capture 2240).
pub fn period_then_optional_start(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let period = first_i32(args)?;
    let start_round = match args {
        [_] => 1,
        [_, start] => parse_i32(start)?,
        _ => return None,
    };
    Some(ParsedConditionKind::RoundInterval {
        period,
        start_round,
    })
}

/// 3-15's field rule 1048 十四行诗的帮助 (skill 70045, effect 61049: 「周期性缴械随机敌人」) gives
/// 4051 缴械 under each of the arg-less conditions 48001..48005 (type None in the client tables).
/// It counts each wave's full rounds: official 1003 disarmed at the end of rounds 1 and 4 of wave 1
/// and rounds 7, 10, 13 after wave 2 came in during round 6 (not round 16); 1124 at round 1, then
/// 3, 6, 9 after wave 2 came in during round 2 (not 12). Two firings for wave 1 and three for
/// wave 2 use the five conditions once each.
pub fn sonnet_rule_round(opcode: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty().then_some(())?;
    let (wave, wave_round) = match opcode {
        48001 => (1, 1),
        48002 => (1, 4),
        48003 => (2, 1),
        48004 => (2, 4),
        48005 => (2, 7),
        _ => return None,
    };
    Some(ParsedConditionKind::WaveRound { wave, wave_round })
}

/// 45301: 3-15's machines (-3/-4, wave 2) cast 2233/2234 (`45301#3#1`) at the end of rounds 7, 10,
/// 13, 16 after coming in during round 6 (official 1003) and of rounds 3, 6, 9, 12 after coming in
/// during round 2 (1124): every 3 rounds from their own first full round.
pub fn owner_period_then_start(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [period, start_round] = parse_fixed(args)?;
    Some(ParsedConditionKind::OwnerRoundInterval {
        period,
        start_round,
    })
}

pub fn round_start_interval(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [period, start_round] = parse_fixed(args)?;
    Some(ParsedConditionKind::RoundStartInterval {
        period,
        start_round,
    })
}

pub(super) fn interval_matches(round: i32, start: i32, period: i32) -> bool {
    period > 0 && round >= start && (i64::from(round) - i64::from(start)) % i64::from(period) == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LifecycleMode {
    BattleStart,
    EnterFight,
    Unconditional,
    RoundStart,
    CardSetup,
    BeforeApResolve,
    AfterRoundStart,
    None,
}
