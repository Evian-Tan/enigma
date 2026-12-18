use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffSetState},
    },
    skill::{
        action::{RedOrBlueSpend, SkillInvocation, SkillRequest},
        buff_act::registry::BuffActKind,
        condition::extra::ExtraSkillKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};
use sonettobuf::effect_type_enum::EffectType;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [threshold, justice, peace, balance]
        if *threshold > 0 && [justice, peace, balance].iter().all(|skill_id| **skill_id > 0))
}

/// 898 RedOrBlueChangeTrigger (神行): `delta` per layer.
pub fn supports_change_trigger(args: &[i32]) -> bool {
    matches!(args, [delta] if *delta != 0)
}

/// The 897 threshold after the owner's 神行 layers ("八灵震慴需要的宣威安众数量-1", up to 2).
/// Officially two layers fire 八灵震慴·虎 at 4 points (2026-12-13 19:15: 001080, 001142,
/// 001156) and one at 5 after 疾 granted it.
fn effective_threshold(managers: &BattleManagers, owner_uid: i64, threshold: i32) -> i32 {
    let delta: i32 = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == owner_uid
                && super::is_kind(feature, BuffActKind::RedOrBlueChangeTrigger)
        })
        .filter_map(|feature| {
            let delta = *feature.values.get(1)?;
            let layers = managers
                .buff
                .snapshot(owner_uid, feature.buff_uid)?
                .layer
                .unwrap_or(1)
                .max(1);
            Some(delta * layers)
        })
        .sum();
    (threshold + delta).max(1)
}

pub fn append(current: Option<&str>, act_id: i32, color: i32, count: i32) -> Option<String> {
    if !(1..=3).contains(&color) || count <= 0 {
        return None;
    }
    let mut colors = parse(current, act_id)?;
    colors.extend(std::iter::repeat_n(color, count as usize));
    Some(format_state(act_id, &colors))
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::AllyAction(action) = event else {
        return None;
    };
    let [threshold, justice_skill, peace_skill, balance_skill] = subscriber.args.as_slice() else {
        return None;
    };
    let buff = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?;
    let act_id = subscriber.key.definition.opcode;
    let mut colors = parse(buff.act_common_params.as_deref(), act_id)?;
    let mut ops = Vec::new();
    // 方相传人: an ally's actively played card from a 强梁既出 zone adds its zone's colour once
    // its action is over (after any colour the skill itself added).
    if let Some(color) = zone_color(managers, action) {
        colors.push(color);
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::SetStateSnapshot(
            BuffSetState {
                origin: super::command_origin(subscriber)?,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                params: Some(format_state(act_id, &colors)),
                act_info: None,
                ex_info: None,
            },
        ))));
    }
    let threshold =
        usize::try_from(effective_threshold(managers, subscriber.owner_uid, *threshold)).ok()?;
    if colors.len() < threshold {
        return Some(ops);
    }

    let (consumed, remaining) = colors.split_at(threshold);
    let (justice_twice, peace_twice) = totals(consumed);
    let skill_id = match justice_twice.cmp(&peace_twice) {
        std::cmp::Ordering::Greater => *justice_skill,
        std::cmp::Ordering::Less => *peace_skill,
        std::cmp::Ordering::Equal => *balance_skill,
    };
    let origin = super::command_origin(subscriber)?;
    let params = if remaining.is_empty() {
        String::new()
    } else {
        format_state(subscriber.key.definition.opcode, remaining)
    };
    // 八灵震慴 is an extra action: in the official capture of 2026-12-12 纸信圈儿's force field
    // spends 2 灵光 on it, the psychube 434211 counts it and it sets off 除厄 on 梁月.
    let mut eight_spirits = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id,
    });
    eight_spirits.extra_skill_kind = Some(ExtraSkillKind::ExtraAction);
    eight_spirits.red_or_blue_spend = RedOrBlueSpend {
        justice_halves: justice_twice,
        peace_halves: peace_twice,
    };

    ops.extend([
        RuleOp::Command(BattleCommand::Buff(BuffCommand::SetStateSnapshot(
            BuffSetState {
                origin,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                params: Some(params),
                act_info: None,
                ex_info: None,
            },
        ))),
        RuleOp::EffectMarker(
            crate::engine::skill::rule::output::EffectMarker::new(
                subscriber.owner_uid,
                EffectType::Redorbluecountexskill as i32,
                0,
                0,
            )
            .with_reserve_id(i64::from(skill_id))
            .with_reserve_str(format!(
                "{}#{}",
                decimal_half(justice_twice),
                decimal_half(peace_twice)
            )),
        ),
        RuleOp::Skill(eight_spirits),
    ]);
    Some(ops)
}

/// The 强梁既出 zone colour of an action, if it was an actively played card from a zone:
/// 1 left (安众), 2 right (宣威), 3 both (half of each).
fn zone_color(
    managers: &BattleManagers,
    action: &crate::engine::skill::action::ActionEvent,
) -> Option<i32> {
    use crate::engine::skill::action::SkillExecutionMode;
    let active = matches!(
        action.mode,
        SkillExecutionMode::Active | SkillExecutionMode::DirectBig
    );
    if !active || action.card_index <= 0 || (action.extra_skill_kind != 0 && !action.played_card_extra) {
        return None;
    }
    let area = managers
        .card
        .played()
        .iter()
        .find(|played| played.card_index == action.card_index)?
        .card
        .area_red_or_blue?;
    (1..=3).contains(&area).then_some(area)
}

fn parse(current: Option<&str>, act_id: i32) -> Option<Vec<i32>> {
    let Some(current) = current.filter(|current| !current.is_empty()) else {
        return Some(Vec::new());
    };
    let mut parts = current.split('#');
    (parts.next()?.parse::<i32>().ok()? == act_id).then_some(())?;
    parts
        .map(|color| {
            color
                .parse::<i32>()
                .ok()
                .filter(|color| (1..=3).contains(color))
        })
        .collect()
}

fn format_state(act_id: i32, colors: &[i32]) -> String {
    std::iter::once(act_id.to_string())
        .chain(colors.iter().map(i32::to_string))
        .collect::<Vec<_>>()
        .join("#")
}

fn totals(colors: &[i32]) -> (i32, i32) {
    colors
        .iter()
        .fold((0, 0), |(justice, peace), color| match color {
            1 => (justice, peace + 2),
            2 => (justice + 2, peace),
            3 => (justice + 1, peace + 1),
            _ => (justice, peace),
        })
}

fn decimal_half(value: i32) -> String {
    format!("{}.{}", value / 2, if value % 2 == 0 { 0 } else { 5 })
}

#[cfg(test)]
mod tests;
