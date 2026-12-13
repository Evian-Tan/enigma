use super::*;
use database::db::game::tasks::NoviceHero;
use database::models::game::heros::UserHeroModel;
use sqlx::sqlite::SqlitePoolOptions;

fn tables() -> &'static config::GameDB {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    config::configs::get()
}

fn progress(state: &NoviceState, listener: &str, param: &str) -> Option<i32> {
    state_progress(tables(), state, listener, param)
}

fn hero(hero_id: i32, level: i32, rank: i32, talent: i32, cubes: i32, faith: i32) -> NoviceHero {
    NoviceHero {
        hero_id,
        level,
        rank,
        faith,
        talent,
        cubes,
    }
}

#[test]
fn hero_conditions_read_accumulated_levels_careers_and_ranks() {
    // 十四行诗 3023 is Mineral (career 1), APPLe 3028 Star (2), 小春雀儿 3006 Plant (3).
    let state = NoviceState {
        heroes: vec![
            hero(3023, 40, 2, 3, 6, 100_000),
            hero(3028, 23, 1, 2, 4, 212),
            hero(3006, 10, 1, 1, 4, 0),
        ],
        ..Default::default()
    };

    assert_eq!(progress(&state, "HeroReachLevelCount", "level=10,career=1"), Some(1));
    assert_eq!(progress(&state, "HeroReachLevelCount", "level=15,career=3"), Some(0));
    assert_eq!(progress(&state, "HeroReachLevelCount", "level=18"), Some(2));
    // "洞悉1层10级" is the accumulated level 40.
    assert_eq!(progress(&state, "HeroReachLevelCount", "level=40,career=1"), Some(1));
    assert_eq!(progress(&state, "HeroLevel", "3028"), Some(23));
    assert_eq!(progress(&state, "HeroLevel", "3035"), Some(0));
    assert_eq!(progress(&state, "HeroRank", "3023"), Some(2));
    assert_eq!(progress(&state, "HeroRankCount", "2"), Some(1));
    assert_eq!(progress(&state, "HeroTalentCount", "talent=2"), Some(2));
    assert_eq!(progress(&state, "HeroReachCubeCount", "6"), Some(1));
    assert_eq!(progress(&state, "HeroReachFaithCount", "20"), Some(1));
}

#[test]
fn story_weekwalk_room_and_psychube_conditions_read_the_save() {
    let state = NoviceState {
        // 101 is a normal story chapter, 201 a hard one, 501 a resource chapter.
        dungeons: vec![
            (101, 10103, 2),
            (101, 10105, 1),
            (201, 20101, 2),
            (501, 50101, 1),
        ],
        // 101 and 102 are Surface layers 1 and 2 (type 1); 9011 is a Deep map (type 3).
        weekwalk_battles: vec![(101, 2), (101, 3), (102, 1), (9011, 3)],
        finished_weekwalk_maps: vec![101],
        room_heroes: 4,
        room_level: 2,
        placed_blocks: 23,
        equips: vec![(10, 0, 1), (25, 1, 1)],
        ..Default::default()
    };

    assert_eq!(progress(&state, "EpisodeFinish", "10103"), Some(1));
    // 10406 chains to the fairy-tale stage 406, which the 4TH story tasks name.
    let fairy_tale = NoviceState {
        dungeons: vec![(104, 10406, 2)],
        ..Default::default()
    };
    assert_eq!(progress(&fairy_tale, "EpisodeFinish", "406"), Some(1));
    assert_eq!(progress(&fairy_tale, "EpisodeFinish", "410"), Some(0));
    assert_eq!(progress(&state, "EpisodeFinish", "10103#10105#10107"), Some(2));
    assert_eq!(progress(&state, "EpisodePassCount", "50101"), Some(1));
    assert_eq!(progress(&state, "DungeonPassTotal", "2"), Some(1));
    // Normal and hard story stars both count.
    assert_eq!(progress(&state, "MainChapterStar", ""), Some(5));
    assert_eq!(progress(&state, "WeekwalkStar", "1"), Some(5));
    assert_eq!(progress(&state, "WeekwalkStarTotal", "1#2"), Some(6));
    assert_eq!(progress(&state, "WeekwalkLayerId", "101"), Some(1));
    assert_eq!(progress(&state, "WeekwalkLayerId", "103"), Some(0));
    assert_eq!(progress(&state, "RoomHeroCount", ""), Some(4));
    assert_eq!(progress(&state, "RoomLevel", ""), Some(2));
    assert_eq!(progress(&state, "EditBlockCount", ""), Some(23));
    assert_eq!(progress(&state, "EquipLvReachCount", "10"), Some(2));
    assert_eq!(progress(&state, "EquipLvReachCount", "25"), Some(1));
    assert_eq!(progress(&state, "DoneCountTotal", "EquipBreakLv1"), Some(1));
    // Counted only through events.
    assert_eq!(progress(&state, "DoneCountTotal", "UseClothSkill"), None);
}

#[test]
fn shop_conditions_use_goods_bought_before() {
    // 171120 is sold in 荒原构想 (store 171); 111101 in 低阶柜台 for 迷途之声 (currency 10);
    // 梦境记述 (store 160) sells for 梦境流体 (currency 22).
    let state = NoviceState {
        bought_goods: vec![171120, 111101],
        ..Default::default()
    };

    assert_eq!(progress(&state, "BuyStoreGoodsTotal", "171#172#173"), Some(1));
    assert_eq!(progress(&state, "CurrencyDecTotal", "10"), Some(1));
    assert_eq!(progress(&state, "CurrencyDecTotal", "22"), Some(0));
}

#[test]
fn prepose_lists_open_once_every_task_is_claimed() {
    let claimed = [40001, 40002];
    assert!(novice_task_open("", |id| claimed.contains(&id)));
    assert!(novice_task_open("40001#40002", |id| claimed.contains(&id)));
    assert!(!novice_task_open("40001#40002#40003", |id| claimed.contains(&id)));
}

#[tokio::test]
async fn novice_tasks_follow_the_save_and_open_in_waves() {
    let _ = tables();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (81, 'novice-tasks', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let heroes = UserHeroModel::new(81, pool.clone());
    heroes.create_hero(3023).await.unwrap();
    heroes.create_hero(3028).await.unwrap();
    // 40007: 十四行诗 to Lv.23. 40015: APPLe to Insight I, opens after 40008.
    sqlx::query("UPDATE heroes SET level = 23 WHERE user_id = 81 AND hero_id = 3023")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE heroes SET rank = 2 WHERE user_id = 81 AND hero_id = 3028")
        .execute(&pool)
        .await
        .unwrap();

    let mut manager = TaskManager::new(81);
    let info = manager.get_info(&pool, vec![4]).await.unwrap();
    let task = |id: i32| info.task_info.iter().find(|task| task.id == id).unwrap();
    assert_eq!((task(40007).progress, task(40007).has_finished), (23, true));
    assert_eq!((task(40015).progress, task(40015).has_finished), (2, true));
    assert_eq!(task(40008).progress, 1);

    assert!(manager.finish(&pool, 40015).await.is_err(), "40008 is not claimed yet");
    let claim = manager.finish(&pool, 40007).await.unwrap();
    assert_eq!(claim.reply.finish_count, Some(1));
    assert!(!claim.material_changes.is_empty(), "40007 pays 微尘 and 利齿子儿");
}

/// Run against a copy of a save:
/// `NOVICE_SAVE_COPY=<db> NOVICE_USER=<id> cargo test -p logic novice_progress_on_a_save_copy -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn novice_progress_on_a_save_copy() {
    let tables = tables();
    let path = std::env::var("NOVICE_SAVE_COPY").expect("NOVICE_SAVE_COPY");
    let user: i64 = std::env::var("NOVICE_USER")
        .expect("NOVICE_USER")
        .parse()
        .unwrap();
    let pool = sqlx::SqlitePool::connect(&format!("sqlite:{path}")).await.unwrap();
    let updated = sync_novice_tasks(&pool, tables, user).await.unwrap();
    let tasks = novice_tasks(&pool, user).await.unwrap();
    let finished = tasks.values().filter(|task| task.has_finished).count();
    println!("moved {} tasks; {} of {} now claimable", updated.len(), finished, tasks.len());
    let mut rows: Vec<_> = tables.online_guide_tasks().collect();
    rows.sort_by_key(|row| row.id);
    for row in rows {
        let task = &tasks[&row.id];
        println!(
            "{} {:>3}/{:<3} {} {} {}",
            row.id,
            task.progress,
            row.max_progress,
            if task.has_finished { "DONE" } else { "    " },
            row.listener_type,
            row.listener_param
        );
    }
}
