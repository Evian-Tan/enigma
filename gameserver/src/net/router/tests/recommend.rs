use super::*;
use sonettobuf::{GetEpisodeHeroRecommendReply, GetEpisodeHeroRecommendRequest};

#[tokio::test]
async fn recommended_teams_answer_with_an_empty_list() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 931;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'episode-hero-recommend', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(4);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut data = Vec::new();
    GetEpisodeHeroRecommendRequest {
        episode_id: Some(13_500_424),
    }
    .encode(&mut data)
    .unwrap();
    let request = ClientPacket {
        sequence: 1,
        cmd_id: CmdId::GetEpisodeHeroRecommendCmd as i16,
        up_tag: 7,
        data,
    }
    .encode();

    dispatch_command(&mut ctx, request).await.unwrap();

    let CommandPacket::Reply {
        cmd_id,
        body,
        result_code,
        up_tag,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("the recommendation request did not get a reply");
    };
    assert_eq!(cmd_id, CmdId::GetEpisodeHeroRecommendCmd);
    assert_eq!(result_code, 0);
    assert_eq!(up_tag, 7);
    assert!(GetEpisodeHeroRecommendReply::decode(&*body).unwrap().racommends.is_empty());
    assert!(packets.try_recv().is_err(), "no error push before or after the reply");
}
