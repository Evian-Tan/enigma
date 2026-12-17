use crate::engine::skill::rule::output::RuleOp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerActionKind {
    Prompt,
    /// `trigger_action` Summon: param1 monster, param3 combat position (param2 is a client delay).
    Summon {
        model_id: i32,
        position: i32,
    },
}

/// One configured `trigger_action` row the server answers with a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerAction {
    pub trigger_id: i32,
    pub action_id: i32,
    pub kind: TriggerActionKind,
}

pub type WaveStartAction = TriggerAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleTriggerError {
    InvalidWave { trigger_id: i32, value: String },
    InvalidActionId { trigger_id: i32, value: String },
    MissingAction { trigger_id: i32, action_id: i32 },
    InvalidPromptId { action_id: i32, value: String },
    MissingPrompt { action_id: i32, prompt_id: i32 },
    InvalidSummon { action_id: i32, value: String },
    InvalidTriggerParam { trigger_id: i32, value: String },
}

impl TriggerAction {
    /// The effect-999 marker every action step opens with; its number is the action id.
    pub fn rule_op(self) -> RuleOp {
        RuleOp::EffectMarker {
            target_uid: super::rules::DEFENDER_SIDE_UID,
            effect_type: sonettobuf::effect_type_enum::EffectType::Trigger as i32,
            effect_num: self.action_id,
            effect_num1: None,
            config_effect: 0,
            reserve_id: None,
            reserve_str: None,
        }
    }
}

#[cfg(test)]
pub fn wave_start_actions(
    db: &config::configs::GameDB,
    battle_id: i32,
    wave: i32,
) -> Result<Vec<WaveStartAction>, BattleTriggerError> {
    crate::catalog::configured_wave_start_actions(db, battle_id, wave)
}

#[cfg(test)]
mod tests;
