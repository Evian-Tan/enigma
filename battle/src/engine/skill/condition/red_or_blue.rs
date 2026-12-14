//! 梁月's 八灵震慴 effects that scale with the 宣威/安众 it spent (condition PerRedOrBlue).

use crate::engine::skill::{
    condition::parse::{ParsedConditionKind, parse_fixed},
    target::TargetContext,
};

/// `color#per`: 1 counts 安众, 2 宣威, 3 both; once per `per` points (half points round down).
pub fn per_spend(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [color, per] = parse_fixed(args)?;
    ((1..=3).contains(&color) && per > 0).then_some(ParsedConditionKind::PerRedOrBlue { color, per })
}

pub(crate) fn spend_count(context: &TargetContext, color: i32, per: i32) -> i32 {
    let spend = context.red_or_blue_spend;
    let halves = match color {
        1 => spend.peace_halves,
        2 => spend.justice_halves,
        3 => spend.justice_halves + spend.peace_halves,
        _ => 0,
    };
    halves / (2 * per.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::skill::action::RedOrBlueSpend;

    #[test]
    fn counts_whole_points_of_the_chosen_color() {
        let context = TargetContext {
            red_or_blue_spend: RedOrBlueSpend {
                justice_halves: 7,
                peace_halves: 5,
            },
            ..Default::default()
        };
        assert_eq!(spend_count(&context, 2, 1), 3);
        assert_eq!(spend_count(&context, 1, 1), 2);
        assert_eq!(spend_count(&context, 3, 1), 6);
        assert_eq!(spend_count(&TargetContext::default(), 3, 1), 0);
        assert!(per_spend(703203, "PerRedOrBlue", &["3".into(), "1".into()]).is_some());
        assert!(per_spend(703203, "PerRedOrBlue", &["4".into(), "1".into()]).is_none());
    }
}
