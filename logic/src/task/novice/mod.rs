//! Novice tasks (task_guide, task type 4).
//!
//! Most of their listeners read account state, so their progress is recomputed
//! from the save instead of being counted: a player who levelled a hero or
//! cleared a stage before the task opened still gets the credit. The listeners
//! that count actions (EpisodePassCount, DungeonPassTotal, DoneCountTotal,
//! CurrencyDecTotal, BuyStoreGoodsTotal) are fed by task events; their state
//! value here is only a lower bound for what the save already proves. Progress
//! never goes down.

use super::*;
use database::db::game::tasks::NoviceState;

/// Main story chapters: normal (1) and hard (2). "在故事中累计获得N星" counts
/// both; Activity 113 asks for up to 660 story stars, more than the normal
/// chapters alone hold.
const MAIN_STORY_CHAPTER_TYPES: [i32; 2] = [1, 2];

pub(super) async fn sync_novice_tasks(
    db: &SqlitePool,
    tables: &config::GameDB,
    player_id: i64,
) -> Result<Vec<UserTask>, AppError> {
    let novice = task_db::TaskType::Novice.id();
    let mut tasks = novice_tasks(db, player_id).await?;
    if tables
        .online_guide_tasks()
        .any(|row| !tasks.contains_key(&row.id))
    {
        task_db::ensure_tasks_for_type(db, player_id, task_db::TaskType::Novice).await?;
        tasks = novice_tasks(db, player_id).await?;
    }
    let state = task_db::novice_state(db, player_id).await?;

    let mut updated = Vec::new();
    for row in tables.online_guide_tasks() {
        let Some(task) = tasks.get(&row.id) else {
            continue;
        };
        let Some(value) = state_progress(tables, &state, &row.listener_type, &row.listener_param)
        else {
            continue;
        };
        let progress = value.clamp(0, row.max_progress.max(1));
        if progress <= task.progress {
            continue;
        }
        if let Some(task) =
            task_db::sync_progress(db, player_id, novice, row.id, progress, row.max_progress)
                .await?
        {
            updated.push(task);
        }
    }
    Ok(updated)
}

async fn novice_tasks(db: &SqlitePool, player_id: i64) -> Result<HashMap<i32, UserTask>, AppError> {
    Ok(
        task_db::list_by_types(db, player_id, vec![task_db::TaskType::Novice.id()])
            .await?
            .into_iter()
            .map(|task| (task.task_id, task))
            .collect(),
    )
}

/// Whether every task in `prepose` has been claimed, which is when the client
/// shows (and lets the player claim) a novice task.
pub(super) fn novice_task_open(prepose: &str, claimed: impl Fn(i32) -> bool) -> bool {
    ids(prepose).all(claimed)
}

pub(super) fn state_progress(
    tables: &config::GameDB,
    state: &NoviceState,
    listener_type: &str,
    listener_param: &str,
) -> Option<i32> {
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    // A normal story stage also clears the fairy-tale stage it chains to: the story
    // tasks for chapter 4 name 406/410/416/421, the chainEpisode of 10406/10410/...
    let cleared = |episode_id: i32| {
        state.dungeons.iter().any(|(_, id, star)| {
            *star > 0
                && (*id == episode_id
                    || tables
                        .episode
                        .get(*id)
                        .is_some_and(|episode| episode.chain_episode == episode_id))
        })
    };
    let hero_count = |matches: &dyn Fn(&database::db::game::tasks::NoviceHero) -> bool| {
        count(state.heroes.iter().filter(|hero| matches(hero)).count())
    };
    let chapter_type = |chapter_id: i32| tables.chapter.get(chapter_id).map(|chapter| chapter.r#type);
    let weekwalk_stars = |matches: &dyn Fn(&config::weekwalk::Weekwalk) -> bool| {
        state
            .weekwalk_battles
            .iter()
            .filter(|(map_id, _)| tables.weekwalk.get(*map_id).is_some_and(matches))
            .map(|(_, star)| (*star).max(0))
            .sum::<i32>()
    };

    Some(match listener_type {
        "EpisodeFinish" | "EpisodePassCount" => {
            count(ids(listener_param).filter(|id| cleared(*id)).count())
        }
        "DungeonPassTotal" => {
            let types: Vec<i32> = ids(listener_param).collect();
            count(
                state
                    .dungeons
                    .iter()
                    .filter(|(chapter_id, _, star)| {
                        *star > 0 && chapter_type(*chapter_id).is_some_and(|t| types.contains(&t))
                    })
                    .count(),
            )
        }
        "MainChapterStar" => state
            .dungeons
            .iter()
            .filter(|(chapter_id, _, _)| {
                chapter_type(*chapter_id).is_some_and(|t| MAIN_STORY_CHAPTER_TYPES.contains(&t))
            })
            .map(|(_, _, star)| (*star).max(0))
            .sum(),
        "HeroReachLevelCount" => {
            let level = named_param(listener_param, "level")?;
            let career = named_param(listener_param, "career");
            hero_count(&|hero| {
                hero.level >= level
                    && career.is_none_or(|career| {
                        tables
                            .character
                            .get(hero.hero_id)
                            .is_some_and(|character| character.career == career)
                    })
            })
        }
        "HeroLevel" => hero_value(state, listener_param, |hero| hero.level),
        "HeroRank" => hero_value(state, listener_param, |hero| hero.rank),
        "HeroRankCount" => {
            let rank = listener_param.trim().parse().ok()?;
            hero_count(&|hero| hero.rank >= rank)
        }
        "HeroTalentCount" => {
            let talent = named_param(listener_param, "talent")?;
            hero_count(&|hero| hero.talent >= talent)
        }
        "HeroReachCubeCount" => {
            let cubes = listener_param.trim().parse().ok()?;
            hero_count(&|hero| hero.cubes >= cubes)
        }
        "HeroReachFaithCount" => {
            let percent = listener_param.trim().parse().ok()?;
            hero_count(&|hero| tables.faith_percent(hero.faith) >= percent)
        }
        "EquipLvReachCount" => {
            let level: i32 = listener_param.trim().parse().ok()?;
            count(state.equips.iter().filter(|(lv, _, _)| *lv >= level).count())
        }
        "RoomHeroCount" => state.room_heroes,
        "RoomLevel" => state.room_level,
        "EditBlockCount" => state.placed_blocks,
        "WeekwalkStar" => {
            let layer: i32 = listener_param.trim().parse().ok()?;
            weekwalk_stars(&|map| map.layer == layer)
        }
        "WeekwalkStarTotal" => {
            let types: Vec<i32> = ids(listener_param).collect();
            weekwalk_stars(&|map| types.contains(&map.r#type))
        }
        "WeekwalkLayerId" => {
            let map_id: i32 = listener_param.trim().parse().ok()?;
            i32::from(state.finished_weekwalk_maps.contains(&map_id))
        }
        "BuyStoreGoodsTotal" => {
            let stores: Vec<i32> = ids(listener_param).collect();
            i32::from(state.bought_goods.iter().any(|goods_id| {
                tables
                    .store_goods
                    .get(*goods_id)
                    .is_some_and(|goods| ids(&goods.store_id).any(|id| stores.contains(&id)))
            }))
        }
        "CurrencyDecTotal" => {
            let currency: i32 = listener_param.trim().parse().ok()?;
            i32::from(state.bought_goods.iter().any(|goods_id| {
                tables
                    .store_goods
                    .get(*goods_id)
                    .is_some_and(|goods| {
                        costs_currency(&goods.cost, currency) || costs_currency(&goods.cost2, currency)
                    })
            }))
        }
        "DoneCountTotal" => match listener_param {
            "EquipBreakLv1" => i32::from(state.equips.iter().any(|(_, breaks, _)| *breaks >= 1)),
            _ => return None,
        },
        _ => return None,
    })
}

fn ids(param: &str) -> impl Iterator<Item = i32> + '_ {
    param
        .split('#')
        .filter_map(|part| part.trim().parse::<i32>().ok())
}

/// `named_param("level=40,career=3", "career") == Some(3)`.
fn named_param(param: &str, name: &str) -> Option<i32> {
    param.split(',').find_map(|part| {
        let (key, value) = part.split_once('=')?;
        (key.trim() == name)
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

fn hero_value(
    state: &NoviceState,
    hero_param: &str,
    value: impl Fn(&database::db::game::tasks::NoviceHero) -> i32,
) -> i32 {
    let Ok(hero_id) = hero_param.trim().parse::<i32>() else {
        return 0;
    };
    state
        .heroes
        .iter()
        .find(|hero| hero.hero_id == hero_id)
        .map_or(0, value)
}

/// Whether a goods cost ("2#10#100|1#110101#2") spends `currency`.
fn costs_currency(cost: &str, currency: i32) -> bool {
    cost.split('|').any(|part| {
        let mut fields = part.split('#').map(str::trim);
        fields.next() == Some("2") && fields.next().and_then(|id| id.parse().ok()) == Some(currency)
    })
}

#[cfg(test)]
mod tests;
