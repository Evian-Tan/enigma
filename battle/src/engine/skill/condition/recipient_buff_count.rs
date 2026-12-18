use crate::engine::skill::target::TargetRequest;

use super::{
    ParsedCondition, query,
    registry::{AFTER_HIT_BUFF_ID_COUNT_KEY, PER_STATUS_TYPE_COUNT_KEY},
};

pub(crate) fn applies(target: &TargetRequest, conditions: &[ParsedCondition]) -> bool {
    target.code == 0
        && target.raw.is_empty()
        && query::find(conditions, &|condition| {
            AFTER_HIT_BUFF_ID_COUNT_KEY.matches(condition.opcode, &condition.type_name)
        })
        .is_some()
}

/// 85203 on a slot that hits the skill's target counts that target's status types, though the
/// condition names the caster (103): 11-11 命运与理想之争 530000631 (`85203#5` on 103, `30014` on
/// 0) added 2 genesis hits on 玛丽安娜 holding 掩护 + 31260151 (official 1225) and 1 on 卡卡尼亚
/// holding 掩护 only (1339, 11-11 厄险), while the knight held 5 status types both times.
pub(crate) fn counts_hit_target_status_types(
    condition_target: &TargetRequest,
    behavior_target: &TargetRequest,
    conditions: &[ParsedCondition],
) -> bool {
    condition_target.code == crate::engine::skill::target::request::SOURCE_TARGET_CODE
        && behavior_target.code == 0
        && behavior_target.raw.is_empty()
        && query::find(conditions, &|condition| {
            PER_STATUS_TYPE_COUNT_KEY.matches(condition.opcode, &condition.type_name)
        })
        .is_some()
}
