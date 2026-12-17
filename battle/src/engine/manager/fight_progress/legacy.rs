use sonettobuf::Fight;

use super::{FightProgressChange, FightProgressError, FightProgressState};
use crate::engine::skill::rule::CommandOrigin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyProgressInit {
    pub origin: CommandOrigin,
    pub initial: i32,
    pub max: i32,
    pub show_id: i32,
    pub skill_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyProgressAdd {
    pub origin: CommandOrigin,
    pub amount: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyProgressClear {
    pub origin: CommandOrigin,
}

/// `ProgressUseSkill` spending a full bar on the skill it casts at `target_uid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyProgressConsume {
    pub origin: CommandOrigin,
    pub target_uid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyProgressDelta {
    pub max: i32,
    pub delta: i32,
    /// The skill target a `ProgressUseSkill` spend names on the wire; `None` for plain changes.
    pub spent_on: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct LegacyProgress {
    value: Option<i32>,
    max: Option<i32>,
}

impl LegacyProgress {
    pub(super) fn seed(fight: &Fight) -> Self {
        Self {
            value: fight.progress,
            max: fight.progress_max,
        }
    }

    pub(super) fn initialize(
        &mut self,
        command: LegacyProgressInit,
    ) -> Result<FightProgressChange, FightProgressError> {
        if command.max <= 0
            || !(0..=command.max).contains(&command.initial)
            || command.show_id < 0
            || command.skill_id <= 0
        {
            return Err(FightProgressError::InvalidDefinition);
        }
        self.value = Some(command.initial);
        self.max = Some(command.max);
        Ok(FightProgressChange {
            origin: command.origin,
            state: FightProgressState {
                id: 0,
                max: command.max,
                value: command.initial,
                show_id: command.show_id,
                skill_id: command.skill_id,
            },
        })
    }

    pub(super) fn is_full(&self) -> bool {
        self.max
            .is_some_and(|max| max > 0 && self.value == Some(max))
    }

    pub(super) fn sync(&self, fight: &mut Fight) {
        fight.progress = self.value;
        fight.progress_max = self.max;
    }

    pub(super) fn add(
        &mut self,
        command: LegacyProgressAdd,
    ) -> Result<Option<LegacyProgressDelta>, FightProgressError> {
        if command.amount == 0 {
            return Err(FightProgressError::InvalidDefinition);
        }
        let (before, max) = self.checked_value()?;
        // A negative amount lowers the bar, never below empty.
        let after = before.saturating_add(command.amount).clamp(0, max);
        self.value = Some(after);
        Ok((after != before).then_some(LegacyProgressDelta {
            max,
            delta: after - before,
            spent_on: None,
        }))
    }

    pub(super) fn clear(&mut self) -> Result<Option<LegacyProgressDelta>, FightProgressError> {
        let (before, max) = self.checked_value()?;
        self.value = Some(0);
        Ok((before > 0).then_some(LegacyProgressDelta {
            max,
            delta: -before,
            spent_on: None,
        }))
    }

    /// Empties a full bar for `ProgressUseSkill`. Official 寒气弥漫 captures show the spend as
    /// `Progresschange` of minus the whole bar, aimed at the cast's target.
    pub(super) fn consume(
        &mut self,
        command: LegacyProgressConsume,
    ) -> Result<Option<LegacyProgressDelta>, FightProgressError> {
        let (before, max) = self.checked_value()?;
        self.value = Some(0);
        Ok((before > 0).then_some(LegacyProgressDelta {
            max,
            delta: -before,
            spent_on: Some(command.target_uid),
        }))
    }

    fn checked_value(&self) -> Result<(i32, i32), FightProgressError> {
        let (Some(before), Some(max)) = (self.value, self.max) else {
            return Err(FightProgressError::MissingProgress(0));
        };
        if max <= 0 || !(0..=max).contains(&before) {
            return Err(FightProgressError::InvalidStoredProgress(0));
        }
        Ok((before, max))
    }
}
