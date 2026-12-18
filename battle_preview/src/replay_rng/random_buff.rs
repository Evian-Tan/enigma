use battle::tooling::{
    replay::{ConfiguredRuleKey, RandomBuffChoice},
    scan::{SkillEffectCatalog, behavior},
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType};

/// 20022 AddBuffRanTypeId draws from an ordinary pool, one target's grants dealt to the slots in
/// slot order: 10-22's 统筹仪式 gives each target 2 from 【状态异常集合】 (slot 1), then 1 more
/// under 颂祷 (slot 2), the target's BuffAdds following that order (official 1024/1040).
fn ran_type_choices(
    effect: &battle::tooling::scan::ParsedSkillEffect,
    source_uid: i64,
    target_uid: i64,
    ids: &[i32],
) -> Vec<RandomBuffChoice> {
    let mut slots = effect
        .slots
        .iter()
        .filter(|slot| {
            behavior::registry::find(&slot.behavior).is_some_and(|definition| {
                matches!(
                    (definition.key.opcode, definition.key.type_name),
                    (20022, "AddBuffRanTypeId") | (20023, "AddBuffRanTypeGroup")
                )
            }) && behavior::random_arsenal_pool(&slot.behavior).is_none()
        })
        .collect::<Vec<_>>();
    slots.sort_by_key(|slot| slot.behavior.slot);
    // Only when every random pool slot is one of these: a 20021 draw sharing the pool makes the
    // split ambiguous, left to the general rule.
    let other_pools = effect.slots.iter().any(|slot| {
        behavior::registry::find(&slot.behavior)
            .is_some_and(|definition| definition.key.opcode == 20021)
    });
    if other_pools {
        return Vec::new();
    }
    let mut choices = Vec::new();
    // 60043 AddBuffByWeight: one pick per slot (10-19 圣像的庇佑, official 1312).
    for slot in effect.slots.iter() {
        let rule = &slot.behavior;
        let Some(definition) = behavior::registry::find(rule)
            .filter(|definition| definition.key.opcode == 60043)
        else {
            continue;
        };
        let Some(pool) = behavior::weighted_buff_pool(rule) else {
            continue;
        };
        if let Some(id) = ids.iter().copied().find(|id| pool.contains(id)) {
            choices.push(RandomBuffChoice {
                rule: ConfiguredRuleKey::new(rule.effect_id, rule.slot, definition.key),
                source_uid,
                target_uid,
                buff_ids: vec![id],
            });
        }
    }
    if !choices.is_empty() {
        return choices;
    }
    let mut cursor = 0;
    for slot in slots {
        let rule = &slot.behavior;
        let (Some(pool), Some(count)) = (
            behavior::random_buff_pool(rule),
            rule.arg(1).and_then(|count| usize::try_from(count).ok()),
        ) else {
            break;
        };
        let pool: Vec<i32> = pool;
        let drawn = ids
            .get(cursor..)
            .unwrap_or_default()
            .iter()
            .copied()
            .take_while(|id: &i32| pool.contains(id))
            .take(count)
            .collect::<Vec<_>>();
        if count == 0 || drawn.len() != count {
            break;
        }
        cursor += count;
        let Some(definition) = behavior::registry::find(rule) else {
            break;
        };
        choices.push(RandomBuffChoice {
            rule: ConfiguredRuleKey::new(rule.effect_id, rule.slot, definition.key),
            source_uid,
            target_uid,
            buff_ids: drawn,
        });
    }
    choices
}

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<RandomBuffChoice> {
    fn visit(catalog: &SkillEffectCatalog, step: &FightStep, choices: &mut Vec<RandomBuffChoice>) {
        if let Some((effect, source_uid)) = step
            .act_id
            .and_then(|id| catalog.get(id))
            .zip(step.from_id.filter(|uid| *uid != 0))
            && effect
                .slots
                .iter()
                .all(|slot| behavior::registry::find(&slot.behavior).is_some())
        {
            let mut grants = Vec::<(i64, Vec<i32>)>::new();
            for record in &step.act_effect {
                if record.effect_type != Some(EffectType::Buffadd as i32) {
                    continue;
                }
                let Some((target_uid, buff)) = record.target_id.zip(record.buff.as_ref()) else {
                    continue;
                };
                let Some(buff_id) = buff.buff_id.filter(|_| buff.from_uid == Some(source_uid))
                else {
                    continue;
                };
                if let Some((_, ids)) = grants.iter_mut().find(|(uid, _)| *uid == target_uid) {
                    ids.push(buff_id);
                } else {
                    grants.push((target_uid, vec![buff_id]));
                }
            }
            for (target_uid, ids) in grants {
                let typed = ran_type_choices(effect, source_uid, target_uid, &ids);
                if !typed.is_empty() {
                    choices.extend(typed);
                    continue;
                }
                let mut candidates = effect.slots.iter().filter_map(|slot| {
                    let rule = &slot.behavior;
                    let definition = behavior::registry::find(rule)?;
                    if definition.key.opcode != 20021
                        || definition.key.type_name != "AddBuffRanId"
                        || !behavior::is_supported(rule)
                    {
                        return None;
                    }
                    let pool = behavior::random_buff_pool(rule)?;
                    let selected = ids
                        .iter()
                        .copied()
                        .filter(|id| pool.contains(id))
                        .collect::<Vec<_>>();
                    let competing_draws = effect
                        .slots
                        .iter()
                        .filter(|other| !std::ptr::eq(*other, slot))
                        .map(|other| {
                            let other_rule = &other.behavior;
                            let other_definition = behavior::registry::find(other_rule).unwrap();
                            if let Some(other_pool) = behavior::random_buff_pool(other_rule) {
                                if !other_pool.iter().any(|id| selected.contains(id)) {
                                    return 0;
                                }
                                if other_definition.key != definition.key
                                    || other_pool != pool
                                    || other_rule.slot <= rule.slot
                                {
                                    return selected.len();
                                }
                                return other_rule.arg(1).unwrap_or_default().max(0) as usize;
                            }
                            usize::from(
                                (other_definition.references)(other_rule)
                                    .buffs
                                    .iter()
                                    .any(|id| selected.contains(id)),
                            ) * selected.len()
                        })
                        .sum::<usize>();
                    (rule.arg(1) == Some(selected.len() as i32)
                        && !selected.is_empty()
                        && competing_draws < selected.len()
                        && selected
                            .iter()
                            .enumerate()
                            .all(|(index, id)| !selected[..index].contains(id)))
                    .then_some(RandomBuffChoice {
                        rule: ConfiguredRuleKey::new(rule.effect_id, rule.slot, definition.key),
                        source_uid,
                        target_uid,
                        buff_ids: selected,
                    })
                });
                if let Some(choice) = candidates.next()
                    && candidates.next().is_none()
                {
                    choices.push(choice);
                }
            }
        }
        // A round-start passive grants with no act on the step: 10-19 圣像的庇佑 1194008's
        // 60043 pick shows as an act-0 BuffAdd whose fromUid is the holder (official 1312).
        if step.act_id.unwrap_or_default() == 0 {
            let rules = catalog.weighted_buff_rules();
            for record in &step.act_effect {
                if record.effect_type != Some(EffectType::Buffadd as i32) {
                    continue;
                }
                let Some((target_uid, buff)) = record.target_id.zip(record.buff.as_ref()) else {
                    continue;
                };
                let (Some(buff_id), Some(source_uid)) =
                    (buff.buff_id, buff.from_uid.filter(|uid| *uid != 0))
                else {
                    continue;
                };
                let mut matching = rules.iter().filter(|(_, _, _, pool)| pool.contains(&buff_id));
                if let Some((effect_id, slot, key, _)) = matching.next()
                    && matching.next().is_none()
                {
                    choices.push(RandomBuffChoice {
                        rule: ConfiguredRuleKey::new(*effect_id, *slot, *key),
                        source_uid,
                        target_uid,
                        buff_ids: vec![buff_id],
                    });
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

#[cfg(test)]
mod tests;
