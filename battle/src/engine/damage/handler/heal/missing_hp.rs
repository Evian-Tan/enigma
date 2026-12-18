use super::*;
use crate::engine::manager::{HpExecution, hp::HpCommandError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingHpHeal {
    pub(super) origin: CommandOrigin,
    pub(super) source_uid: i64,
    pub(super) target_uid: i64,
    pub(super) basis_uid: i64,
    pub(super) rate: i32,
    pub(super) config_effect: i32,
    pub(super) healing_done: i32,
    pub(super) critical: Option<super::super::CriticalHealMultiplier>,
}

impl MissingHpHeal {
    /// A heal of `rate` permille of `basis_uid`'s missing HP read when it lands, so each target
    /// of one cast sees the HP the earlier ones already restored: 兔毛手袋's 30470171 heals
    /// herself (crit 2485) and then 小叶尼塞 / 维拉 from her smaller missing HP, 1102 each
    /// (official 2030, 13-20 厄险; ratios 0.30 single vs 0.22 second target across 182 samples).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lost_hp(
        origin: CommandOrigin,
        source_uid: i64,
        target_uid: i64,
        basis_uid: i64,
        rate: i32,
        config_effect: i32,
        attack_attributes: &[(AttrId, i32)],
        critical: Option<super::super::CriticalHealMultiplier>,
    ) -> Self {
        Self {
            origin,
            source_uid,
            target_uid,
            basis_uid,
            rate,
            config_effect,
            healing_done: super::attack_healing_done(attack_attributes),
            critical,
        }
    }

    pub(crate) fn settle(
        self,
        managers: &mut BattleManagers,
    ) -> Result<Option<HpExecution>, HpCommandError> {
        let missing = managers.origin_attribute(self.basis_uid, AttrId::LostHp);
        let mut amount = modified(
            scale_permille(missing, self.rate),
            self.source_uid,
            self.target_uid,
            managers,
            &[(AttrId::HealingDone, self.healing_done)],
        );
        if let Some(critical) = self.critical {
            amount = critical.apply(amount);
        }
        if amount <= 0 {
            return Ok(None);
        }
        managers
            .execute_rule_hp(HpCommand::Heal(HpHeal {
                origin: self.origin,
                source_uid: self.source_uid,
                target_uid: self.target_uid,
                amount,
                config_effect: self.config_effect,
                kind: if self.critical.is_some() {
                    HpHealKind::Critical
                } else {
                    HpHealKind::Normal
                },
            }))
            .map(Some)
    }
}
