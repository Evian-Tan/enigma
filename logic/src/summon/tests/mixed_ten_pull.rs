use super::*;

/// Official 4.0 capture 1046, pool 40161 (cost1 `独一调·不渝者的领航 | 独一律`): with no ten-pull
/// ticket a ten-pull uses up the pool's single tickets, tops up with 独一律 (#470), and pays the
/// pulls still missing with 180 crystals each (#488: the last 7 独一律 + 3 × 180).
#[tokio::test]
async fn ten_pull_mixes_single_tickets_then_crystals() {
    let data = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data);
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'test', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    let pool = config::configs::get().summon_pool.get(40161).unwrap();
    let set_items = |navigator: i32, unilog: i32| {
        let db = db.clone();
        async move {
            sqlx::query("DELETE FROM items WHERE user_id = 1")
                .execute(&db)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO items (user_id, item_id, quantity) VALUES (1, 140138, ?), (1, 140001, ?)",
            )
            .bind(navigator)
            .bind(unilog)
            .execute(&db)
            .await
            .unwrap();
        }
    };

    set_items(5, 12).await;
    let quote = crate::summon::cost::quote(&db, 1, pool, 10).await.unwrap();
    assert_eq!(quote.cost.items, vec![(140138, 5), (140001, 5)]);
    assert!(quote.cost.currencies.is_empty());

    set_items(0, 7).await;
    sqlx::query("INSERT INTO currencies (user_id, currency_id, quantity) VALUES (1, 2, 1000)")
        .execute(&db)
        .await
        .unwrap();
    let quote = crate::summon::cost::quote(&db, 1, pool, 10).await.unwrap();
    assert_eq!(quote.cost.items, vec![(140001, 7)]);
    assert_eq!(quote.cost.currencies, vec![(2, 540)]);

    set_items(0, 0).await;
    sqlx::query("UPDATE currencies SET quantity = 100 WHERE user_id = 1 AND currency_id = 2")
        .execute(&db)
        .await
        .unwrap();
    assert!(crate::summon::cost::quote(&db, 1, pool, 10).await.is_err());
}
