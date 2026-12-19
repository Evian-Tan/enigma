//! Activity type 155: an event currency dropped by stages while the event is open.
//!
//! 4.0's 14004 「4.0活动掉落」 gives 银禧门票 (currency 4001) in main-story, hard and resource
//! chapters: `cost stamina × 10 × multiplier` (activity155_const row 1 `1#10`, as the client's
//! DungeonRewardView shows it). 48 official clears on 12-17/18 all match, ×1, ×2 and ×4 alike;
//! the server reports it in EndDungeonPush.dropBonus with type 3.
//!
//! The extra `itemId2` (`10#30#3#0`, 苦目软糖) has odds the captures do not pin (×1: 14 of 41;
//! ×4: three 1s and three 3s); the user set them 12-19: each multiplier rolls 85% for one.

const ACTIVITY_TYPE_ID: i32 = 155;
const CURRENCY_TYPE: i32 = 2;
const POWER_ITEM_TYPE: i32 = 10;
const RATIO_CONST_ID: i32 = 1;
/// Chance per multiplier of the extra power item, in permille (user's choice, 12-19).
pub const EXTRA_DROP_PERMILLE: u32 = 850;

/// The event's window; without a loaded server config (other crates' tests) none is open.
fn open_window(activity_id: i32) -> Option<&'static super::schedule::ActivitySchedule> {
    #[cfg(test)]
    return super::schedule::get(activity_id);
    #[cfg(not(test))]
    common::try_activity_schedule()
        .binary_search_by_key(&activity_id, |row| row.id)
        .ok()
        .map(|index| &common::try_activity_schedule()[index])
        .filter(|row| row.enabled)
}

fn active_drop(
    episode: &config::episode::Episode,
    now_ms: i64,
) -> Option<&'static config::activity155_drop::Activity155Drop> {
    if episode.battle_id == 0 {
        return None;
    }
    let now = u64::try_from(now_ms).ok()?;
    let tables = config::configs::get();
    tables.activity155_drop.iter().find(|row| {
        row.chapter_id == episode.chapter_id
            && tables.activity.get(row.activity_id).is_some_and(|activity| {
                activity.type_id == ACTIVITY_TYPE_ID
                    && open_window(row.activity_id)
                        .is_some_and(|window| (window.start_time..=window.end_time).contains(&now))
            })
    })
}

/// The extra power item (苦目软糖) a clear earns: one per multiplier that rolls under
/// `EXTRA_DROP_PERMILLE`.
pub fn act155_extra_drop<R: rand::Rng + ?Sized>(
    episode: &config::episode::Episode,
    multiplier: i32,
    now_ms: i64,
    rng: &mut R,
) -> Option<(i32, i32)> {
    let drop = active_drop(episode, now_ms)?;
    let mut parts = drop.item_id2.split('#').map(|part| part.trim().parse::<i32>().ok());
    let (kind, item_id) = (parts.next()??, parts.next()??);
    if kind != POWER_ITEM_TYPE || item_id <= 0 {
        return None;
    }
    let count = (0..multiplier.max(1))
        .filter(|_| rng.random_range(0..1000) < EXTRA_DROP_PERMILLE)
        .count() as i32;
    (count > 0).then_some((item_id, count))
}

/// The event currency and amount a clear of `episode` earns now, if a type-155 event covers its
/// chapter.
pub fn act155_stage_drop(
    episode: &config::episode::Episode,
    multiplier: i32,
    now_ms: i64,
) -> Option<(i32, i32)> {
    let tables = config::configs::get();
    let drop = active_drop(episode, now_ms)?;
    let mut parts = drop.item_id1.split('#').map(|part| part.trim().parse::<i32>().ok());
    let (kind, currency_id) = (parts.next()??, parts.next()??);
    if kind != CURRENCY_TYPE || currency_id <= 0 {
        return None;
    }
    let ratio = tables
        .activity155_const
        .get(RATIO_CONST_ID)
        .and_then(|row| row.value2.split('#').nth(1)?.trim().parse::<i32>().ok())
        .filter(|ratio| *ratio > 0)?;
    let cost = episode
        .cost
        .split('#')
        .nth(2)
        .and_then(|cost| cost.trim().parse::<i32>().ok())
        .filter(|cost| *cost > 0)?;
    Some((
        currency_id,
        cost.saturating_mul(ratio).saturating_mul(multiplier.max(1)),
    ))
}

#[cfg(test)]
mod tests {
    use super::act155_stage_drop;

    #[test]
    fn jubilee_ticket_drop_is_stamina_times_ten_times_multiplier() {
        let data = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data);
        let tables = config::configs::get();
        // 12-17 13:25 official: 3-15 (10315, 14 stamina) dropped 140 银禧门票.
        let now = 1_797_522_457_668;
        let stage = tables.episode.get(10315).unwrap();
        assert_eq!(act155_stage_drop(stage, 1, now), Some((4001, 140)));
        assert_eq!(act155_stage_drop(stage, 4, now), Some((4001, 560)));
        let story_node = tables
            .episode
            .iter()
            .find(|episode| episode.chapter_id == 114 && episode.battle_id == 0)
            .unwrap();
        assert_eq!(act155_stage_drop(story_node, 1, now), None);
        // Before the event opens nothing drops.
        assert_eq!(act155_stage_drop(stage, 1, 1_790_000_000_000), None);

        // 苦目软糖 (power item 30): one per multiplier at 85%; never more than the multiplier.
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut total = 0;
        for _ in 0..1000 {
            if let Some((item_id, count)) = super::act155_extra_drop(stage, 4, now, &mut rng) {
                assert_eq!(item_id, 30);
                assert!((1..=4).contains(&count));
                total += count;
            }
        }
        assert!((3200..=3600).contains(&total), "{total}");
        assert_eq!(super::act155_extra_drop(story_node, 1, now, &mut rng), None);
    }
}
