use super::*;
use rand::Rng;

pub(super) async fn use_equipment_level_item(
    db: &SqlitePool,
    player_id: i64,
    item_id: u32,
    target_uid: i64,
    effect: &str,
) -> Result<(), AppError> {
    let tables = config::configs::get();
    let equip = equipment_db::get_equipment_by_uid(db, player_id, target_uid)
        .await
        .map_err(|_| AppError::InvalidRequest)?;
    if equip.count <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let equip_config = tables
        .equip
        .get(equip.equip_id)
        .ok_or(AppError::InvalidRequest)?;
    if !equipment_level_item_allows(effect, equip_config) {
        return Err(AppError::InvalidRequest);
    }
    let (max_break, max_level) = tables
        .max_equip_progression(equip_config.rare)
        .map(|row| (row.break_level, row.level))
        .ok_or(AppError::InvalidRequest)?;
    if equip.level >= max_level && equip.break_lv >= max_break {
        return Err(AppError::InvalidRequest);
    }

    if !equipment_db::consume_item_and_max_equipment(
        db, player_id, item_id, target_uid, max_level, max_break,
    )
    .await?
    {
        return Err(AppError::InsufficientItems);
    }
    Ok(())
}

fn equipment_level_item_allows(effect: &str, equip: &config::equip::Equip) -> bool {
    let mut parts = effect.split('|');
    match parts
        .next()
        .and_then(|part| part.parse::<i32>().ok())
        .and_then(EquipmentLevelEffectType::from_id)
    {
        Some(EquipmentLevelEffectType::All) => {
            let rare = parts
                .next()
                .and_then(|part| part.split('#').next())
                .and_then(|part| part.parse::<i32>().ok())
                .unwrap_or(5);
            equip.rare == rare && equip.is_exp_equip == 0 && equip.is_sp_refine == 0
        }
        Some(EquipmentLevelEffectType::Specify) => {
            parts.any(|part| part.parse::<i32>().ok() == Some(equip.id))
        }
        _ => false,
    }
}

/// Random parcels. An item whose effect is a bare reward id (特阶秘物包裹, 利齿子儿帝国 and
/// so on) is rolled once per parcel. 初阶/中阶/高阶秘物包裹 and 共鸣晶匣·随机 point at
/// reward rows that only exist on the official server, so each gives one random entry of
/// the matching pick-one chest instead. Other items are left to the usual effect parsing.
pub(super) fn random_parcel_rewards(
    item_id: i32,
    effect: &str,
    quantity: i32,
) -> Option<reward::RewardSet> {
    const REBUILT_POOLS: [(i32, i32); 4] = [
        (491003, 481005), // 初阶秘物包裹 -> 初阶秘物匣子
        (491004, 481006), // 中阶秘物包裹 -> 中阶秘物匣子
        (491007, 481007), // 高阶秘物包裹 -> 高阶秘物匣子
        (491005, 481010), // 共鸣晶匣·随机 -> 共鸣晶匣
    ];
    const MAX_AT_ONCE: i32 = 9_999;

    let effect = effect.trim();
    if effect.is_empty() || !effect.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let reward_id = effect.parse::<i32>().ok()?;
    let tables = config::configs::get();
    let pool_item = REBUILT_POOLS
        .iter()
        .find(|(parcel, _)| *parcel == item_id)
        .map(|(_, chest)| *chest);
    if tables.reward(reward_id).is_none() && pool_item.is_none() {
        return None;
    }
    let quantity = quantity.max(1);
    if quantity > MAX_AT_ONCE {
        return Some(reward::RewardSet::default());
    }

    let mut rng = rand::rng();
    let mut rewards = reward::RewardSet::default();
    if tables.reward(reward_id).is_some() {
        let rates = common::drop_rates::get();
        for _ in 0..quantity {
            rewards.extend(reward::roll_reward_id(reward_id, 0, rates, &mut rng));
        }
    } else {
        let pool = pool_item
            .and_then(|chest| tables.item.get(chest))
            .map(|chest| {
                chest
                    .effect
                    .split('|')
                    .map(reward::parse)
                    .filter(|entry| !entry.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if pool.is_empty() {
            return Some(rewards);
        }
        for _ in 0..quantity {
            rewards.extend(pool[rng.random_range(0..pool.len())].clone());
        }
    }
    Some(reward::merged(rewards))
}

pub(super) fn target_item_rewards(effect: &str, target_id: i32) -> Option<reward::RewardSet> {
    let reward_segments = effect
        .split('|')
        .map(reward::parse)
        .filter(|rewards| !rewards.is_empty())
        .collect::<Vec<_>>();
    if !reward_segments.is_empty() {
        return reward_segments
            .into_iter()
            .find(|rewards| reward_has_id(rewards, target_id))
            .or_else(|| {
                effect
                    .split('|')
                    .nth(target_id as usize)
                    .map(reward::parse)
                    .filter(|rewards| !rewards.is_empty())
            });
    }

    if target_id > 0
        && effect_ids(effect).contains(&target_id)
        && config::configs::get().character.get(target_id).is_some()
    {
        let mut selected = reward::RewardSet::default();
        selected.heroes.push((target_id, 1));
        return Some(selected);
    }

    None
}

fn reward_has_id(rewards: &reward::RewardSet, target_id: i32) -> bool {
    rewards.items.iter().any(|(id, _)| *id == target_id as u32)
        || rewards.currencies.iter().any(|(id, _)| *id == target_id)
        || rewards
            .block_packages
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards.heroes.iter().any(|(id, _)| *id == target_id)
        || rewards.skins.iter().any(|(id, _)| *id == target_id)
        || rewards.equips.iter().any(|(id, _)| *id == target_id)
        || rewards.power_items.iter().any(|(id, _)| *id == target_id)
        || rewards
            .room_buildings
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards
            .special_blocks
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards.antiques.iter().any(|(id, _)| *id == target_id)
        || rewards.insight_items.iter().any(|(id, _)| *id == target_id)
        || rewards.bp_scores.iter().any(|(id, _)| *id == target_id)
}

fn effect_ids(effect: &str) -> Vec<i32> {
    effect
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}
