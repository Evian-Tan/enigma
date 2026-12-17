use super::*;

impl BattleManagers {
    /// Commits one buff transaction and returns its ordered semantic changes.
    pub(crate) fn execute_buff(
        &mut self,
        command: BuffCommand,
    ) -> Result<BuffChanges, BuffCommandError> {
        let plan = self.plan_buff(command, None)?;
        Ok(self.commit_buff(plan))
    }

    pub(crate) fn execute_buff_rolled(
        &mut self,
        command: BuffCommand,
        determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    ) -> Result<BuffChanges, BuffCommandError> {
        let resist_roll = match &command {
            BuffCommand::Grant(grant)
            | BuffCommand::GrantOnDeath(grant)
            | BuffCommand::GrantRelated(buff::RelatedBuffGrant { grant, .. })
            | BuffCommand::GrantSharedAttribute(buff::SharedAttributeGrant { grant, .. })
            | BuffCommand::GrantIndependent(grant)
            | BuffCommand::Accumulate(grant)
            | BuffCommand::GrantUsingChildUid(grant)
            | BuffCommand::GrantUsingNormalUid(grant) => {
                self.resist_roll(grant, determinism)
            }
            BuffCommand::GrantSourceRelative(stateful) => {
                self.resist_roll(&stateful.grant, determinism)
            }
            _ => None,
        };
        let plan = self.plan_buff(command, resist_roll)?;
        Ok(self.commit_buff(plan))
    }

    pub(crate) fn plan_buff(
        &self,
        command: BuffCommand,
        resist_roll: Option<buff::ResistRoll>,
    ) -> Result<BuffPlan, BuffCommandError> {
        let has_attribute_snapshot = matches!(&command, BuffCommand::GrantSharedAttribute(_));
        let source_uid = match &command {
            BuffCommand::Grant(grant)
            | BuffCommand::GrantOnDeath(grant)
            | BuffCommand::GrantRelated(buff::RelatedBuffGrant { grant, .. })
            | BuffCommand::GrantSharedAttribute(buff::SharedAttributeGrant { grant, .. })
            | BuffCommand::GrantIndependent(grant)
            | BuffCommand::Accumulate(grant)
            | BuffCommand::GrantUsingChildUid(grant)
            | BuffCommand::GrantUsingNormalUid(grant) => Some(if grant.source_uid != 0 {
                grant.source_uid
            } else {
                grant.target_uid
            }),
            BuffCommand::GrantStateful(grant)
            | BuffCommand::GrantChild(grant)
            | BuffCommand::GrantArray { grant, .. }
            | BuffCommand::GrantInternalChild(grant) => Some(if grant.source_uid != 0 {
                grant.source_uid
            } else {
                grant.target_uid
            }),
            BuffCommand::GrantSourceRelative(stateful) => Some(if stateful.grant.source_uid != 0 {
                stateful.grant.source_uid
            } else {
                stateful.grant.target_uid
            }),
            BuffCommand::Convert(convert) => Some(convert.source_uid),
            BuffCommand::Replace(replace) | BuffCommand::ReplaceAndResetDuration(replace) => {
                Some(if replace.source_uid != 0 {
                    replace.source_uid
                } else {
                    replace.target_uid
                })
            }
            BuffCommand::ReserveChildUids(reservation) => Some(reservation.target_uid),
            BuffCommand::ReserveGrantUid(reservation) => Some(reservation.target_uid),
            BuffCommand::ChangeDuration(change) => Some(change.target_uid),
            _ => None,
        };
        let source_attack = source_uid.map(|uid| self.attack(uid));
        let source_max_hp = source_uid
            .map(|uid| self.origin_attribute(uid, crate::engine::entity::attr::AttrId::Hp));
        let mut plan = self.buff.plan_with_source_attack(
            &self.hp,
            command,
            buff::GrantInputs {
                source_attack,
                source_max_hp,
                resist_roll,
            },
        )?;
        let fanout_attacks = plan
            .fanout_source_uids()
            .into_iter()
            .map(|uid| (uid, self.attack(uid)))
            .collect();
        plan.initialize_fanout_source_attacks(&fanout_attacks);
        if let Some((source_uid, buff_id)) = plan.source_relative_attribute_source()
            && let Some(act_info) =
                crate::engine::skill::buff_act::each_change_attr_one_way::definition_snapshot(
                    self, buff_id, source_uid,
                )
        {
            plan.initialize_added_snapshot_act_info(act_info);
        }
        if let Some((source_uid, buff_id)) = plan.after_add_attribute_route()
            && let Some(act_info) = crate::engine::skill::buff_act::each_change_attr_one_way_after_add::definition_snapshot(
                self,
                buff_id,
                source_uid,
            )
        {
            plan.initialize_added_and_fanout_snapshot_act_info(act_info);
        }
        if !has_attribute_snapshot
            && let Some((source_uid, target_uid, buff_id)) = plan.each_change_attr_route()
        {
            let values = crate::engine::skill::buff_act::each_change_attr::definition_snapshot(
                self, buff_id, source_uid, target_uid,
            );
            plan.add_attr_snapshots(values);
        }
        if let Some((holder_uid, attrs)) = plan.holder_snapshot_route() {
            let values = attrs
                .into_iter()
                .map(|attr| {
                    let value = match attr {
                        crate::engine::entity::attr::AttrId::Hp => self.hp.max(holder_uid),
                        other => self.origin_attribute(holder_uid, other),
                    };
                    (holder_uid, attr, value)
                })
                .collect();
            plan.add_attr_snapshots(values);
        }
        Ok(plan)
    }

    /// Rolls the target's resistance to a granted status. A grant without one
    /// that completes a stack turning into a resisted status (the third
    /// 【倾心】 → 【魅惑】) rolls for that status, which the transition reads.
    fn resist_roll(
        &self,
        grant: &buff::BuffGrant,
        determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    ) -> Option<buff::ResistRoll> {
        let own = self.buff.buff_resistance(grant.target_uid, grant.buff_id);
        let (buff_id, chance) = match self
            .buff
            .due_stack_replacement(grant.target_uid, grant.buff_id)
        {
            Some(replacement) if own <= 0 => (
                replacement,
                self.buff.buff_resistance(grant.target_uid, replacement),
            ),
            _ => (grant.buff_id, own),
        };
        (chance > 0 && chance < 1000).then(|| buff::ResistRoll {
            target_uid: grant.target_uid,
            buff_id,
            resisted: determinism.roll_status_resist(
                buff_id,
                grant.source_uid,
                grant.target_uid,
                chance,
            ),
        })
    }

    pub(crate) fn commit_buff(&mut self, plan: BuffPlan) -> BuffChanges {
        let mut changes = self.buff.commit(&self.hp, plan);
        for target_uid in changes
            .change
            .removed
            .iter()
            .map(|removed| removed.target_uid)
            .collect::<std::collections::HashSet<_>>()
        {
            if !self.buff.has_status(target_uid, buff::BuffStatus::Shield) {
                let value = self.hp.shield(target_uid);
                if value > 0
                    && let Some(buff_uid) = changes.change.removed.iter().find_map(|removed| {
                        if removed.target_uid != target_uid {
                            return None;
                        }
                        let buff_id = removed.buff.buff_id?;
                        (self.catalog().buff_status(buff_id)? == buff::BuffStatus::Shield)
                            .then_some(removed.buff.uid)
                            .flatten()
                    })
                {
                    changes.shield_removed.push(buff::BuffShieldRemoveResult {
                        target_uid,
                        buff_uid,
                        value,
                    });
                }
                self.hp.set_shield(target_uid, 0);
            }
        }
        changes
    }
}
