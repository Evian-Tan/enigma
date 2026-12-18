use super::BuffDefinition;
use crate::engine::skill::buff_act::registry::BuffActKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BuffTypeRule {
    /// Rejects grants of these buff types while held.
    Refuse(&'static [i32]),
    /// A grant replaces a held buff of the same type, whichever rank it is.
    ReplaceRank,
    /// One target per source: a grant takes the type off the source's other
    /// targets first.
    SingleHolder,
    SeparateAttributeGrants,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SingleGrantRule {
    MissingPrecast,
    Attribute,
}

macro_rules! buff_type_rules {
    ($($(#[doc = $doc:literal])* $type_id:literal => $rule:expr;)*) => {
        pub(super) fn rule(type_id: i32) -> Option<BuffTypeRule> {
            match type_id {
                $($type_id => Some($rule),)*
                _ => None,
            }
        }

        #[cfg(test)]
        const TYPE_IDS: &[i32] = &[$($type_id),*];
    };
}

buff_type_rules! {
    1000 => BuffTypeRule::SeparateAttributeGrants;
    2000 => BuffTypeRule::SeparateAttributeGrants;
    /// J ultimate: "does not gain [Burn] stacks from this attack".
    30940191 => BuffTypeRule::Refuse(&[4150001]);
    /// Refuse Absolute Defense.
    8092 => BuffTypeRule::Refuse(&[1026, 1027]);
    /// Refuse Chorus.
    8304 => BuffTypeRule::Refuse(&[8111]);
    31210132 => BuffTypeRule::Refuse(&[31210131]);
    116330041 => BuffTypeRule::Refuse(&[116330040]);
    /// 耐寒性 / 冷适应 "可抵御【深寒】": official 10-4 captures show every enemy holding
    /// 耐寒性 rejecting the 寒气弥漫 【深寒】 grant (type 110500101).
    110500102 => BuffTypeRule::Refuse(&[110500101]);
    110500103 => BuffTypeRule::Refuse(&[110500101]);
    /// Rhiannon Babble-Gabble: ATK +12/13/14% for 3 rounds, one copy across ranks.
    31460111 => BuffTypeRule::ReplaceRank;
    /// Rhiannon Sneaky-Peeky: Max HP +12/13/14% for 3 rounds, one copy across ranks.
    31460121 => BuffTypeRule::ReplaceRank;
    /// 灰调蓝 【晶体压电】: the opening 31350171 gives way to 31350111 (official capture).
    31350111 => BuffTypeRule::ReplaceRank;
    /// 告死鸟 【高温焊合】: "同时只能存在1个"; officially re-casting on another
    /// enemy removes it from the previous one first.
    31320113 => BuffTypeRule::SingleHolder;
    /// 6-8 镜中虚幻 1179001: the mirror mark moves to a random 卡卡尼亚 every 2 rounds, the
    /// previous holder losing it first (official 0345 R2/R4/R6/R8).
    11790012 => BuffTypeRule::SingleHolder;
}

pub(super) fn refuses(holder_type: i32, incoming_type: i32) -> bool {
    matches!(rule(holder_type), Some(BuffTypeRule::Refuse(types)) if types.contains(&incoming_type))
}

pub(super) fn replaces_rank(type_id: i32) -> bool {
    rule(type_id) == Some(BuffTypeRule::ReplaceRank)
}

pub(super) fn single_holder(type_id: i32) -> bool {
    rule(type_id) == Some(BuffTypeRule::SingleHolder)
}

pub(super) fn single_grant_rule(definition: &BuffDefinition) -> Option<SingleGrantRule> {
    let features = definition.features();
    if features.iter().any(|feature| {
        feature.kind == Some(BuffActKind::AddCardByNoCard) && feature.arguments_supported
    }) {
        return Some(SingleGrantRule::MissingPrecast);
    }

    (rule(definition.effective_type_id()) == Some(BuffTypeRule::SeparateAttributeGrants)
        && !features.is_empty()
        && features.iter().all(|feature| {
            feature.kind == Some(BuffActKind::Attr)
                && feature.effect_time == 0
                && feature.arguments_supported
        }))
    .then_some(SingleGrantRule::Attribute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_names_configured_buff_types() {
        crate::test_support::init_config();
        let types = &crate::test_support::game_data().skill_bufftype;
        for &type_id in TYPE_IDS {
            assert!(types.get(type_id).is_some(), "rule key {type_id}");
            let Some(rule) = rule(type_id) else {
                panic!("rule key {type_id} has no rule");
            };
            let BuffTypeRule::Refuse(refused) = rule else {
                continue;
            };
            for &refused in refused {
                assert!(types.get(refused).is_some(), "{type_id} refuses {refused}");
            }
        }
    }
}
