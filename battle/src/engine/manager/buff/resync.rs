use super::*;

impl BuffManager {
    /// Preview diagnostics only: reconciles one captured wire buff without emitting gameplay
    /// events or applying grant/removal policy.
    pub(crate) fn resync_observed_present(
        &mut self,
        target_uid: i64,
        buff: BuffInfo,
    ) -> Result<bool, String> {
        let buff_uid = buff
            .uid
            .filter(|uid| *uid > 0)
            .ok_or_else(|| format!("captured buff on target {target_uid} has no valid uid"))?;
        let buff_id = buff.buff_id.filter(|id| *id > 0).ok_or_else(|| {
            format!("captured buff uid={buff_uid} on target {target_uid} has no valid buff id")
        })?;
        let mut changed = false;
        if let Ok(policy) = BuffPolicy::configured(self.catalog().game_data(), buff_id)
            && policy.on_duplicate != DuplicateGrant::AddSeparateCopy
        {
            let stale_uids = self
                .buffs
                .iter()
                .filter(|active| {
                    active.buff.uid != Some(buff_uid)
                        && policy.matches_existing(active, target_uid, buff_id, buff.duration)
                })
                .filter_map(|active| active.buff.uid)
                .collect::<Vec<_>>();
            changed = !stale_uids.is_empty();
            self.buffs.retain(|active| {
                !stale_uids
                    .iter()
                    .any(|uid| active.owner_uid == target_uid && active.buff.uid == Some(*uid))
            });
            for stale_uid in stale_uids {
                self.remove_act_states(stale_uid);
            }
        }
        if let Some(index) = self
            .buffs
            .iter()
            .position(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))
        {
            if self.buffs[index].buff == buff {
                return Ok(changed);
            }
            let semantic_identity_changed = self.buffs[index].buff.buff_id != Some(buff_id)
                || self.buffs[index].buff.from_uid != buff.from_uid;
            if semantic_identity_changed {
                let definition = BuffDefinition::configured(self.catalog().game_data(), buff_id);
                let type_id = definition
                    .as_ref()
                    .map(BuffDefinition::effective_type_id)
                    .unwrap_or_else(|| fallback_type_id(&buff));
                let source_uid = buff.from_uid.unwrap_or(target_uid);
                self.remove_act_states(buff_uid);
                let grant_values = definition
                    .as_ref()
                    .map(|definition| self.plan_grant_values(definition, source_uid))
                    .unwrap_or_default();
                self.buffs[index].definition = definition;
                self.buffs[index].type_id = type_id;
                self.buffs[index].fanout_emitter_uid = None;
                self.buffs[index].fanout_carrier_uid = None;
                self.buffs[index].effective = true;
                self.commit_grant_values(buff_uid, &grant_values);
            }
            let active = &mut self.buffs[index];
            let observed = moxie_field::MoxieField::from_buff(&buff, active.definition.as_ref());
            if !semantic_identity_changed && let Some(field) = &mut active.moxie_field {
                if let Some(observed) = observed {
                    field.observe(observed);
                }
            } else {
                active.moxie_field = observed;
            }
            self.buffs[index].buff = buff;
            return Ok(true);
        }

        let team_type = self
            .team_type(target_uid)
            .ok_or_else(|| format!("captured buff target uid={target_uid} is not in the roster"))?;
        let definition = BuffDefinition::configured(self.catalog().game_data(), buff_id);
        let type_id = definition
            .as_ref()
            .map(BuffDefinition::effective_type_id)
            .unwrap_or_else(|| fallback_type_id(&buff));
        self.allocator_for(team_type).observe(buff_uid);
        let source_uid = buff.from_uid.unwrap_or(target_uid);
        let grant_values = definition
            .as_ref()
            .map(|definition| self.plan_grant_values(definition, source_uid))
            .unwrap_or_default();
        self.buffs.push(ActiveBuff {
            owner_uid: target_uid,
            team_type,
            type_id,
            moxie_field: moxie_field::MoxieField::from_buff(&buff, definition.as_ref()),
            definition,
            fanout_emitter_uid: None,
            fanout_carrier_uid: None,
            array_owner: None,
            effective: true,
            buff,
        });
        self.commit_grant_values(buff_uid, &grant_values);
        Ok(true)
    }

    /// Preview diagnostics only: removes exactly the captured wire instance.
    pub(crate) fn resync_observed_removed(&mut self, target_uid: i64, buff_uid: i64) -> bool {
        let Some(index) = self
            .buffs
            .iter()
            .position(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))
        else {
            return false;
        };
        self.buffs.remove(index);
        self.remove_act_states(buff_uid);
        true
    }

    /// Replay resync: our copy `stale_uid` is the captured `kept_uid` numbered differently; the
    /// captured copy inherits what ours recorded at grant (DoT snapshots), then ours goes.
    pub(crate) fn resync_replace_copy(
        &mut self,
        target_uid: i64,
        stale_uid: i64,
        kept_uid: Option<i64>,
    ) -> bool {
        if let Some(kept_uid) = kept_uid.filter(|kept_uid| {
            self.buffs
                .iter()
                .any(|active| active.owner_uid == target_uid && active.buff.uid == Some(*kept_uid))
        }) {
            fn rekey<K: std::hash::Hash + Eq + Clone, V>(
                map: &mut std::collections::HashMap<K, V>,
                from: impl Fn(&K) -> Option<K>,
            ) {
                let moved = map
                    .keys()
                    .filter_map(|key| from(key).map(|to| (key.clone(), to)))
                    .collect::<Vec<_>>();
                for (old, new) in moved {
                    if !map.contains_key(&new)
                        && let Some(value) = map.remove(&old)
                    {
                        map.insert(new, value);
                    }
                }
            }
            rekey(&mut self.act_states, |(uid, act)| (*uid == stale_uid).then_some((kept_uid, *act)));
            rekey(&mut self.act_values, |(uid, act)| (*uid == stale_uid).then_some((kept_uid, *act)));
            rekey(&mut self.grant_values, |(uid, act)| {
                (*uid == stale_uid).then_some((kept_uid, *act))
            });
            rekey(&mut self.attr_snapshots, |(uid, owner, attr)| {
                (*uid == stale_uid).then_some((kept_uid, *owner, *attr))
            });
        }
        self.resync_observed_removed(target_uid, stale_uid)
    }

    pub(crate) fn finish_observed_resync(&mut self) {
        self.reconcile_transition_progress();
        self.order_owner_copies_by_uid();
    }

    /// A holder's buffs settle oldest uid first: official 1100 (6-10) R7 ticked 兔毛手袋's 301802
    /// (uid 1286) before her 圣火 4150001 (uid 1307), and another hero's 圣火 1340 before her
    /// 301801 1451. A copy the resync renumbered keeps its old slot, so put each holder's copies
    /// back in uid order within the slots that holder already occupies.
    fn order_owner_copies_by_uid(&mut self) {
        let mut owners = Vec::new();
        for active in &self.buffs {
            if !owners.contains(&active.owner_uid) {
                owners.push(active.owner_uid);
            }
        }
        for owner_uid in owners {
            let slots = self
                .buffs
                .iter()
                .enumerate()
                .filter(|(_, active)| active.owner_uid == owner_uid)
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            let mut ordered = slots.clone();
            ordered.sort_by_key(|index| self.buffs[*index].buff.uid.unwrap_or(i64::MAX));
            if ordered == slots {
                continue;
            }
            let moved = ordered
                .iter()
                .map(|index| self.buffs[*index].clone())
                .collect::<Vec<_>>();
            for (slot, active) in slots.into_iter().zip(moved) {
                self.buffs[slot] = active;
            }
        }
    }
}

#[cfg(test)]
mod tests;
