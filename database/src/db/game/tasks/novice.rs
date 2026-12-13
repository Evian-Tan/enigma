use sqlx::SqlitePool;

/// One owned hero, as the novice tasks (task_guide) look at it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoviceHero {
    pub hero_id: i32,
    /// Accumulated level: Insight 1 Lv.10 is 40.
    pub level: i32,
    pub rank: i32,
    pub faith: i32,
    pub talent: i32,
    /// Ideas (talent cubes) placed in the current resonance.
    pub cubes: i32,
}

/// The account state the novice tasks are measured against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoviceState {
    pub heroes: Vec<NoviceHero>,
    /// (level, break_lv, refine_lv) of every psychube.
    pub equips: Vec<(i32, i32, i32)>,
    /// (chapter_id, episode_id, star) of every recorded episode.
    pub dungeons: Vec<(i32, i32, i32)>,
    pub room_heroes: i32,
    pub room_level: i32,
    pub placed_blocks: i32,
    /// (map_id, star) of every Artificial Somnambulism battle.
    pub weekwalk_battles: Vec<(i32, i32)>,
    pub finished_weekwalk_maps: Vec<i32>,
    /// Store goods bought at least once.
    pub bought_goods: Vec<i32>,
}

pub async fn novice_state(pool: &SqlitePool, user_id: i64) -> sqlx::Result<NoviceState> {
    let heroes = sqlx::query_as::<_, (i32, i32, i32, i32, i32, i32)>(
        "SELECT hero.hero_id, hero.level, hero.rank, hero.faith, hero.talent,
                (SELECT COUNT(*) FROM hero_talent_cubes cube WHERE cube.hero_uid = hero.uid)
         FROM heroes hero
         WHERE hero.user_id = ?",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(hero_id, level, rank, faith, talent, cubes)| NoviceHero {
        hero_id,
        level,
        rank,
        faith,
        talent,
        cubes,
    })
    .collect();
    let equips = sqlx::query_as::<_, (i32, i32, i32)>(
        "SELECT level, break_lv, refine_lv FROM equipment WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let dungeons = sqlx::query_as::<_, (i32, i32, i32)>(
        "SELECT chapter_id, episode_id, star FROM user_dungeons WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let room_heroes: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_room_heroes WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    let room_level: Option<i32> =
        sqlx::query_scalar("SELECT room_level FROM user_room_state WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    let placed_blocks: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_blocks WHERE user_id = ? AND block_id >= 0")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    let weekwalk_battles = sqlx::query_as::<_, (i32, i32)>(
        "SELECT map_id, star FROM user_weekwalk_battles WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let finished_weekwalk_maps = sqlx::query_scalar::<_, i32>(
        "SELECT map_id FROM user_weekwalk_maps WHERE user_id = ? AND is_finish = 1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let bought_goods = sqlx::query_scalar::<_, i32>(
        "SELECT goods_id FROM user_store_goods WHERE user_id = ? AND buy_count > 0",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(NoviceState {
        heroes,
        equips,
        dungeons,
        room_heroes: i32::try_from(room_heroes).unwrap_or(i32::MAX),
        room_level: room_level.unwrap_or_default(),
        placed_blocks: i32::try_from(placed_blocks).unwrap_or(i32::MAX),
        weekwalk_battles,
        finished_weekwalk_maps,
        bought_goods,
    })
}
