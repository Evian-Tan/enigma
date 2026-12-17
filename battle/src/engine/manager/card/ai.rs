use rand::Rng;
use sonettobuf::{CardInfo, Fight};

use crate::engine::{
    manager::{
        BattleManagers,
        eureka::{EurekaManager, PowerType},
        ex_point::ExPointManager,
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool, TargetResolver},
    },
};

use super::pool::{active_enemy_entities, active_player_uids, card_for, card_owner_uids};

pub fn generate_ai_deck<R: Rng + ?Sized>(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
    rng: &mut R,
) -> Vec<CardInfo> {
    let enemies = active_enemy_entities(fight);
    if enemies.is_empty() {
        return Vec::new();
    }

    // A card-playing special supporter is a teammate the enemy may aim at
    // (8-19's 181103 was the target of 不幸的厄运 in the 00:34 capture).
    let target_uids = card_owner_uids(fight);
    if target_uids.is_empty() {
        return Vec::new();
    }
    let mut cards = selectable_cards(enemies, ex_point, eureka)
        .into_iter()
        .map(|mut card| {
            card.target_uid = target_uids
                .get(rng.random_range(0..target_uids.len()))
                .copied();
            card
        })
        .collect::<Vec<_>>();
    let candidates = cards.clone();
    let action_count = action_count(candidates.len(), extra_actions);
    cards.truncate(action_count);
    if candidates.is_empty() {
        return cards;
    }
    while cards.len() < action_count {
        let mut card = candidates[rng.random_range(0..candidates.len())].clone();
        card.target_uid = target_uids
            .get(rng.random_range(0..target_uids.len()))
            .copied();
        cards.push(card);
    }
    cards
}

pub(crate) fn generated_ai_action_count(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
) -> usize {
    if active_player_uids(fight).is_empty() {
        return 0;
    }
    let enemies = active_enemy_entities(fight);
    action_count(
        selectable_cards(enemies, ex_point, eureka).len(),
        extra_actions,
    )
}

pub(crate) fn resolve_configured_targets(
    fight: &Fight,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    cards: &mut [CardInfo],
) -> Result<(), String> {
    let pool = TargetPool::from_fight_with_catalog(managers.catalog(), fight);
    resolve_targets(
        &pool,
        managers,
        catalog,
        determinism,
        TargetContext {
            battle_id: fight.battle_id.unwrap_or_default(),
            current_round: fight.cur_round.unwrap_or_default(),
            ..Default::default()
        },
        cards,
    )
}

pub(crate) fn resolve_targets(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    context: TargetContext,
    cards: &mut [CardInfo],
) -> Result<(), String> {
    for card in cards {
        let source_uid = card
            .uid
            .filter(|uid| *uid != 0)
            .ok_or_else(|| "generated AI card has no owner".to_owned())?;
        let runtime_pool = pool.runtime_view_including(managers, Some(source_uid));
        let skill_id = card
            .skill_id
            .filter(|skill_id| *skill_id > 0)
            .ok_or_else(|| "generated AI card has no skill".to_owned())?;
        if catalog.get(skill_id).is_none() {
            return Err(format!(
                "generated AI skill {skill_id} is missing from the effect catalog"
            ));
        }
        let request = catalog.logic_request(skill_id);
        if request.code == 0 {
            return Err(format!(
                "generated AI skill {skill_id} has no configured target"
            ));
        }
        let code = request.code;
        let attack = catalog.is_attack(skill_id);
        let candidates = TargetResolver::resolve_primary_candidates(
            request,
            skill_id,
            source_uid,
            &runtime_pool,
            determinism,
            Some(managers),
            TargetContext {
                runtime_target_uid: card.target_uid.unwrap_or_default(),
                active_skill_id: skill_id,
                active_skill_source_uid: source_uid,
                active_skill_is_attack: attack,
                active_skill_rank: managers.catalog().skill_rank(skill_id),
                active_skill_type: managers.catalog().damage_target_count_kind(code),
                active_skill_effect_tag: catalog.effect_tag(skill_id),
                damage_target_count_kind: managers.catalog().damage_target_count_kind(code),
                ..context
            },
        );
        let target_uid = card
            .target_uid
            .filter(|target_uid| candidates.contains(target_uid))
            .or_else(|| candidates.first().copied())
            .or_else(|| fallback_target(&runtime_pool, source_uid, card.target_uid, attack));
        // Nobody left to aim at (the opposing side is wiped): the fight is about to end, so
        // leave the card alone instead of failing the whole round.
        let Some(target_uid) = target_uid else {
            continue;
        };
        card.target_uid = Some(target_uid);
    }
    Ok(())
}

/// Used when the configured target rule resolves to nobody, e.g. its preferred slot fell
/// this round. Returning an error here used to fail BeginRound and loop the client through
/// reconnects, so pick a sane target instead: attacks keep the target dealt with the card
/// if it is still fielded, otherwise the first fielded opponent; anything else targets its
/// caster.
fn fallback_target(
    pool: &TargetPool,
    source_uid: i64,
    dealt_target: Option<i64>,
    attack: bool,
) -> Option<i64> {
    if !attack {
        return Some(source_uid);
    }
    let field = pool.field_enemies(source_uid);
    dealt_target
        .filter(|uid| field.iter().any(|entity| entity.uid == *uid))
        .or_else(|| field.first().map(|entity| entity.uid))
}

fn selectable_cards(
    enemies: Vec<&sonettobuf::FightEntityInfo>,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
) -> Vec<CardInfo> {
    enemies
        .into_iter()
        .filter_map(|entity| card_for(entity, select_skill(entity, ex_point, eureka)))
        .collect()
}

// One action per enemy that has a skill to play: officially a skill-less summon (20811's
// 281102) adds no card, so the boss alone still plays one card a round (capture 1100).
fn action_count(acting_enemy_count: usize, extra_actions: i32) -> usize {
    if acting_enemy_count == 0 {
        return 0;
    }
    i32::try_from(acting_enemy_count)
        .unwrap_or(i32::MAX)
        .saturating_add(extra_actions)
        .max(0) as usize
}

fn select_skill(
    entity: &sonettobuf::FightEntityInfo,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
) -> Option<i32> {
    let ultimate = entity.ex_skill.filter(|skill_id| *skill_id > 0);
    let uid = entity.uid.unwrap_or_default();
    let boss_power = eureka.get(uid, PowerType::ZongMaoBossEnergy.id());
    if boss_power.max > 0 {
        return if boss_power.is_full() {
            ultimate
        } else {
            entity
                .skill_group1
                .first()
                .or(entity.skill_group2.first())
                .copied()
        };
    }

    let current_ex_point = ex_point.get(uid);
    let required = ultimate
        .map(crate::engine::skill::effect::catalog::configured_big_skill_point)
        .filter(|cost| *cost > 0)
        .unwrap_or(5)
        .saturating_add(entity.expoint_max_add.unwrap_or_default());
    if let Some(ultimate) = ultimate
        && current_ex_point >= required
    {
        return Some(ultimate);
    }

    entity
        .skill_group1
        .first()
        .or(entity.skill_group2.first())
        .copied()
}

#[cfg(test)]
mod fallback_tests {
    use super::*;
    use sonettobuf::{FightEntityInfo, FightTeam};

    fn unit(uid: i64, position: i32, current_hp: i32) -> FightEntityInfo {
        FightEntityInfo {
            uid: Some(uid),
            position: Some(position),
            current_hp: Some(current_hp),
            ..Default::default()
        }
    }

    /// The acting enemy is `-1`; its opponents are `players`.
    fn pool(players: Vec<FightEntityInfo>) -> TargetPool {
        TargetPool::from_fight(&Fight {
            attacker: Some(FightTeam {
                entitys: players,
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![unit(-1, 1, 100)],
                ..Default::default()
            }),
            ..Default::default()
        })
    }

    #[test]
    fn attack_keeps_the_dealt_target_while_it_is_fielded() {
        let pool = pool(vec![unit(10, 2, 100), unit(11, 3, 100)]);
        assert_eq!(fallback_target(&pool, -1, Some(11), true), Some(11));
    }

    #[test]
    fn attack_retargets_when_the_dealt_target_has_fallen() {
        let pool = pool(vec![unit(10, 1, 0), unit(11, 3, 100)]);
        assert_eq!(fallback_target(&pool, -1, Some(10), true), Some(11));
    }

    #[test]
    fn attack_has_no_target_once_every_opponent_is_down() {
        let pool = pool(vec![unit(10, 1, 0)]);
        assert_eq!(fallback_target(&pool, -1, Some(10), true), None);
    }

    #[test]
    fn non_attack_falls_back_to_its_caster() {
        let pool = pool(vec![unit(10, 1, 100)]);
        assert_eq!(fallback_target(&pool, -1, Some(10), false), Some(-1));
    }
}
