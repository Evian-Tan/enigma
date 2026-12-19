use std::collections::BTreeMap;

use battle::tooling::{
    replay::SkillTargetChoice,
    scan::{
        ConditionDriver, SetupStage, SkillEffectCatalog, SkillEffectSlot, behavior,
        behavior::classify::BehaviorKind, is_random_ally_by_rng, is_random_enemy_by_rng,
    },
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

type CastKey = (i32, i64, i32);
type Grant = fn(&SkillEffectCatalog, &FightStep) -> Option<(CastKey, i32)>;

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<SkillTargetChoice> {
    collect(catalog, round, grant)
}

pub(super) fn opening_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit_opening(catalog, step, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), targets)| {
            Some(
                targets?
                    .into_iter()
                    .map(move |target| choice(skill_id, source_uid, target_code, target)),
            )
        })
        .flatten()
        .collect()
}

/// Grants aimed at 201 (the selected enemy and a random other) in any skill, damaging ones
/// included, as the step shows them: every target of the slot's buff, in order
/// (2026-12-13 19:15: 104321730 marked 告死鸟 and 灰调蓝). 206 is one random enemy, read
/// by `choices`.
pub(super) fn single_and_random_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit_single_and_random(catalog, step, &mut choices);
    }
    choices
}

fn visit_single_and_random(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    choices: &mut Vec<SkillTargetChoice>,
) {
    if let (Some(skill_id), Some(source_uid)) = (step.act_id, step.from_id.filter(|uid| *uid != 0))
        && let Some(effect) = catalog.get(skill_id)
    {
        for slot in &effect.slots {
            let code = slot.target.code;
            if code != 201 || catalog.logic_target(skill_id) == code {
                continue;
            }
            let Some(buff_id) = grant_id(slot) else {
                continue;
            };
            let mut targets = Vec::new();
            for effect in &step.act_effect {
                let granted = matches!(
                    effect.effect_type.and_then(|value| EffectType::try_from(value).ok()),
                    Some(EffectType::Buffadd | EffectType::Buffupdate)
                ) && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(buff_id);
                if let Some(target) = effect.target_id.filter(|target| granted && *target != 0)
                    && !targets.contains(&target)
                {
                    targets.push(target);
                }
            }
            if !targets.is_empty() {
                choices.push(SkillTargetChoice {
                    skill_id,
                    source_uid,
                    target_code: code,
                    targets,
                    additional_targets: Vec::new(),
                    crit_targets: Vec::new(),
                    additional_crit_targets: Vec::new(),
                });
            }
        }
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_single_and_random(catalog, child, choices);
    }
}

fn collect(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    select: Grant,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, step, select, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), target)| {
            Some(choice(skill_id, source_uid, target_code, target?))
        })
        .collect()
}

fn choice(skill_id: i32, source_uid: i64, target_code: i32, target: i64) -> SkillTargetChoice {
    SkillTargetChoice {
        skill_id,
        source_uid,
        target_code,
        targets: vec![target],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    select: Grant,
    observations: &mut BTreeMap<CastKey, Option<i64>>,
) {
    if let Some(((skill_id, source_uid, target_code), buff_id)) = select(catalog, step) {
        let target = direct_target(step, source_uid, buff_id);
        observations
            .entry((skill_id, source_uid, target_code))
            .and_modify(|prior| *prior = None)
            .or_insert(target);
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit(catalog, child, select, observations);
    }
}

fn visit_opening(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    observations: &mut BTreeMap<CastKey, Option<Vec<i64>>>,
) {
    // One step is one cast: when its entry and round-start slots read the same key (14-4's
    // 决斗条 grants 决斗对手 from both), it still counts once.
    let mut casts = opening_cast(catalog, step, true).into_iter().collect::<Vec<_>>();
    if let Some(round_cast) = opening_cast(catalog, step, false)
        && !casts.iter().any(|(key, _)| *key == round_cast.0)
    {
        casts.push(round_cast);
    }
    for (key, targets) in casts {
        observations
            .entry(key)
            .and_modify(|prior| *prior = None)
            .or_insert(targets);
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_opening(catalog, child, observations);
    }
}

fn grant(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CastKey, i32)> {
    // The one random-enemy slot of the skill; other slots may do something else (7-12 豆谷盛宴
    // 1194003 also has a 30005 self-loss slot: official 1715 picks 小叶尼塞, 兔毛手袋, 北方哨歌).
    // Any other slot may only act on the caster itself (110160145's 50008 casts on 307 keep
    // their own Lua roll).
    let slots = &catalog.get(step.act_id?)?.slots;
    let mut random = slots
        .iter()
        .filter(|slot| is_random_enemy_by_rng(slot.target.code));
    let slot = random.next()?;
    if random.next().is_some()
        || slots
            .iter()
            .any(|other| !std::ptr::eq(other, slot) && other.target.code != 103)
    {
        return None;
    }
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    checked_grant(catalog, step, slot, source_uid)
}

// Stage rules cast from uid 0. Each random slot grants its own buff, read back in slot order.
/// `entry`: the slots that fire only on entering the fight (14-4 决斗条 119401201 marks a random
/// hero with 决斗对手 at `5`, capture 2124's StartDungeonReply); otherwise the round-start ones.
/// A side rule (-99999) aims at a random enemy of its side, a stage rule (uid 0) at a random ally.
fn opening_cast(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    entry: bool,
) -> Option<(CastKey, Option<Vec<i64>>)> {
    let skill_id = step.act_id?;
    // Slots that only fire on entering the fight never cast inside a round: 13-20 厄险's
    // 32821010 also puts 噩梦 on a random hero at `5`, its `45104#2#2` slot is the round one.
    let entry_only = |slot: &&SkillEffectSlot| {
        slot.compiled_route.as_ref().is_ok_and(|route| {
            !route.branches.is_empty()
                && route.branches.iter().all(|branch| {
                    matches!(branch.driver, Some(ConditionDriver::Setup(setup))
                        if matches!(setup.stage, SetupStage::EnterFight | SetupStage::BattleStart))
                })
        })
    };
    let slots = catalog
        .get(skill_id)?
        .slots
        .iter()
        .filter(|slot| entry_only(slot) == entry)
        .collect::<Vec<_>>();
    let random = slots
        .iter()
        .copied()
        .filter(|slot| {
            is_random_ally_by_rng(slot.target.code)
                || (is_random_enemy_by_rng(slot.target.code)
                    && (entry || matches!(step.from_id, Some(-99999 | -99998))))
        })
        .collect::<Vec<_>>();
    let first = *random.first()?;
    let target_code = first.target.code;
    let source_uid = step.from_id.unwrap_or_default();
    let mut buff_ids = Vec::new();
    for slot in &random {
        if slot.target.code != target_code || slot.compiled_route != first.compiled_route {
            return None;
        }
        let [branch] = slot.compiled_route.as_ref().ok()?.branches.as_slice() else {
            return None;
        };
        let stage_matches = |stage: SetupStage| {
            if entry {
                matches!(stage, SetupStage::EnterFight | SetupStage::BattleStart)
            } else {
                matches!(stage, SetupStage::RoundStart | SetupStage::RoundTransitionStart)
            }
        };
        if !matches!(branch.driver, Some(ConditionDriver::Setup(setup)) if stage_matches(setup.stage))
        {
            return None;
        }
        let (_, buff_id) = checked_grant(catalog, step, slot, source_uid)?;
        if buff_ids.contains(&buff_id) {
            return None;
        }
        buff_ids.push(buff_id);
    }
    if slots.iter().any(|other| {
        !random.iter().any(|slot| std::ptr::eq(*slot, *other))
            && (other.condition_target.code == target_code
                || other.target_from_condition
                || grant_id(other).is_some_and(|id| buff_ids.contains(&id)))
    }) {
        return None;
    }
    let targets = buff_ids
        .iter()
        .map(|buff_id| direct_target(step, source_uid, *buff_id))
        .collect();
    Some(((skill_id, source_uid, target_code), targets))
}

fn checked_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    slot: &SkillEffectSlot,
    source_uid: i64,
) -> Option<(CastKey, i32)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let target = &slot.target;
    let buff_id = grant_id(slot)?;
    (slot
        .compiled_route
        .as_ref()
        // One cast per trigger, whichever branch fires (7-12 豆谷盛宴 1194003 is `5|304`).
        .is_ok_and(|route| !route.branches.is_empty())
        && !slot.target_from_condition
        && slot.condition_target.code != target.code
        && catalog.issues(skill_id).is_empty()
        && !catalog.is_attack(skill_id)
        && catalog.damage_rate(skill_id) == 0
        && catalog.logic_target(skill_id) != target.code
        && target.raw.is_empty())
    .then_some(((skill_id, source_uid, target.code), buff_id))
}

fn grant_id(slot: &SkillEffectSlot) -> Option<i32> {
    let [buff_id] = slot.behavior.args.as_slice() else {
        return None;
    };
    let definition = behavior::registry::find(&slot.behavior)?;
    (definition.kind == BehaviorKind::AddBuff && behavior::is_slot_supported(slot) && *buff_id > 0)
        .then_some(*buff_id)
}

fn direct_target(step: &FightStep, source_uid: i64, buff_id: i32) -> Option<i64> {
    let mutations = step.act_effect.iter().filter_map(|effect| {
        let kind = EffectType::try_from(effect.effect_type?).ok()?;
        (matches!(
            kind,
            EffectType::Buffadd
                | EffectType::Buffupdate
                | EffectType::Buffdel
                | EffectType::Buffdelnoeffect
        ) && effect.buff.as_ref()?.buff_id == Some(buff_id))
        .then_some((kind, effect))
    });
    // A single-holder mark leaves its previous holder first (6-8 1179001: BuffDel on the old
    // 卡卡尼亚, then the BuffAdd on the new one, official 0345).
    let mut mutations = mutations.skip_while(|(kind, _)| {
        matches!(kind, EffectType::Buffdel | EffectType::Buffdelnoeffect)
    });
    let (kind, change) = mutations.next()?;
    if mutations.next().is_some()
        || !matches!(kind, EffectType::Buffadd | EffectType::Buffupdate)
        || change.buff_act_id.unwrap_or_default() != 0
        || change.config_effect.unwrap_or_default() != 0
        || kind == EffectType::Buffadd
            && change.buff.as_ref()?.from_uid.unwrap_or_default() != source_uid
    {
        return None;
    }
    change.target_id.filter(|uid| *uid != 0)
}

#[cfg(test)]
mod tests;
