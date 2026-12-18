use crate::engine::{
    manager::BattleManagers,
    skill::{
        condition::parse::{ParsedConditionKind, first_i32, parse_fixed},
        target::TargetPool,
    },
};

pub(super) fn more_than_permille(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [threshold_permille] = parse_fixed(args)?;
    (0..=1000)
        .contains(&threshold_permille)
        .then_some(ParsedConditionKind::HpRatioAbove { threshold_permille })
}

pub(super) fn above_ratio(
    threshold_permille: i32,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
) -> bool {
    managers.is_some_and(|managers| {
        condition_targets.iter().any(|&uid| {
            let max = i64::from(managers.hp.max(uid));
            let current = i64::from(managers.hp.current(uid));
            max > 0 && current * 1000 > max * i64::from(threshold_permille)
        })
    })
}

/// 4 LifeLessThanTarget: the caster's HP ratio is below the target's. 12-16 厄险 rule 1069
/// 「以弱胜强」 65007 (`4201` on the target, +20% damage): 卡卡尼亚 at 90% hitting a full-HP
/// enemy dealt 812 where 634 was the plain hit, and her full-HP hits on wounded enemies stayed
/// plain (official 1346).
pub fn life_less_than_target(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.iter()
        .all(|arg| arg.trim().is_empty())
        .then_some(ParsedConditionKind::LifeLessThanTarget)
}

pub(super) fn ratio_below_target(
    source_uid: i64,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
) -> bool {
    managers.is_some_and(|managers| {
        let source_max = i64::from(managers.hp.max(source_uid));
        let source_current = i64::from(managers.hp.current(source_uid));
        source_max > 0
            && condition_targets.iter().any(|&uid| {
                let max = i64::from(managers.hp.max(uid));
                let current = i64::from(managers.hp.current(uid));
                max > 0 && source_current * max < current * source_max
            })
    })
}

/// 3 LifeMoreThanTarget: some other living condition target has a lower HP ratio than the
/// caster. 7-12 英勇鸣啼 (1194005, `3302` on 102): the rooster taunts and evens the team's HP
/// only once its teammate 黑豆之王 falls below it (official 1715 R3; both full in R1–R2: none).
pub fn life_more_than_target(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.iter()
        .all(|arg| arg.trim().is_empty())
        .then_some(ParsedConditionKind::LifeMoreThanTarget)
}

pub(super) fn ratio_above_other_target(
    source_uid: i64,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
) -> bool {
    managers.is_some_and(|managers| {
        let source_max = i64::from(managers.hp.max(source_uid));
        let source_current = i64::from(managers.hp.current(source_uid));
        source_max > 0
            && condition_targets.iter().any(|&uid| {
                let max = i64::from(managers.hp.max(uid));
                let current = i64::from(managers.hp.current(uid));
                uid != source_uid && max > 0 && current > 0 && source_current * max > current * source_max
            })
    })
}

pub fn per_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::PerHp {
        interval_permille: first_i32(args)?,
    })
}

/// 72203 / 72204 LifePerGapTimes: one step for every `step` permille the holder's hp is above
/// (positive) or below (negative) the other ally the 108 target names, the highest-attack
/// other ally. 4-10 相形见益 -200 gave +150 then +600 as the holder fell from 70% to 11% while
/// its teammate stayed full (official capture).
pub fn per_gap_times(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [step_permille] = parse_fixed(args)?;
    (step_permille != 0).then_some(ParsedConditionKind::HpGapTimes { step_permille })
}

pub fn hp_gap_times(
    owner_uid: i64,
    step_permille: i32,
    managers: &BattleManagers,
    pool: &TargetPool,
) -> i32 {
    let permille = |uid: i64| {
        let max = managers.hp.max(uid);
        (max > 0).then(|| (managers.hp.current(uid).max(0) as i64 * 1000 / max as i64) as i32)
    };
    let others = pool
        .field_allies(owner_uid)
        .into_iter()
        .filter(|ally| ally.uid != owner_uid && managers.hp.current(ally.uid) > 0)
        .collect::<Vec<_>>();
    let Some(other_uid) = crate::engine::skill::target::resolve::highest_attack(&others, Some(managers))
        .first()
        .copied()
    else {
        return 0;
    };
    let (Some(own), Some(other)) = (permille(owner_uid), permille(other_uid)) else {
        return 0;
    };
    let gap = if step_permille > 0 { own - other } else { other - own };
    (gap / step_permille.abs()).max(0)
}

pub fn per_lost_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [interval_permille] = parse_fixed(args)?;
    (interval_permille > 0).then_some(ParsedConditionKind::PerLostHp { interval_permille })
}

pub fn hit_damage_percent_more_than(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let [threshold_permille] = parse_fixed(args)?;
    (threshold_permille > 0)
        .then_some(ParsedConditionKind::HitDamagePercentMoreThan { threshold_permille })
}

pub fn lost_hp_interval_count(uid: i64, interval_permille: i32, managers: &BattleManagers) -> i32 {
    let max = managers.hp.max(uid);
    if max <= 0 || interval_permille <= 0 {
        return 0;
    }
    let missing_permille =
        ((max - managers.hp.current(uid)).max(0) as i64 * 1000 / max as i64) as i32;
    missing_permille / interval_permille
}

pub fn team_lost_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [team_type, interval_permille, max_count] = parse_fixed(args)?;
    Some(ParsedConditionKind::TeamLostHpPercent {
        team_type,
        interval_permille,
        max_count,
    })
}

pub fn team_lost_hp_count(
    team_type: i32,
    interval_permille: i32,
    max_count: i32,
    managers: &BattleManagers,
    pool: &TargetPool,
) -> i32 {
    if interval_permille <= 0 || max_count <= 0 {
        return 0;
    }
    let team = match team_type {
        1 => &pool.attacker_main,
        2 => &pool.defender_main,
        _ => return 0,
    };
    let (current, max) = team.iter().fold((0_i64, 0_i64), |(current, max), entity| {
        (
            current + i64::from(managers.hp.current(entity.uid).max(0)),
            max + i64::from(managers.hp.max(entity.uid).max(0)),
        )
    });
    if max <= 0 {
        return 0;
    }
    let missing_permille = (max - current).max(0).saturating_mul(1000) / max;
    (missing_permille / i64::from(interval_permille))
        .min(i64::from(max_count))
        .clamp(0, i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_per_hp_condition() {
        assert_eq!(
            per_hp(744203, "PerHp", &["200".into()]),
            Some(ParsedConditionKind::PerHp {
                interval_permille: 200,
            })
        );
    }

    #[test]
    fn parses_exact_per_lost_hp_condition() {
        assert_eq!(
            per_lost_hp(12203, "LostLifePer", &["100".into()]),
            Some(ParsedConditionKind::PerLostHp {
                interval_permille: 100,
            })
        );
    }

    #[test]
    fn parses_team_lost_hp_steps_without_collapsing_the_exact_key() {
        let args = ["1".into(), "50".into(), "5".into()];
        assert_eq!(
            team_lost_hp(697101, "TeamLostHpPercent", &args),
            Some(ParsedConditionKind::TeamLostHpPercent {
                team_type: 1,
                interval_permille: 50,
                max_count: 5,
            })
        );
    }
}
