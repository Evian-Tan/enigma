use super::*;
use sonettobuf::UseBuildingRequest;

#[tokio::test]
async fn placing_a_building_pushes_its_room_task_before_the_reply() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 933;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'room-task-push', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    let building = database::db::game::buildings::create_building(&pool, player_id, 5002)
        .await
        .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut data = Vec::new();
    UseBuildingRequest {
        uid: Some(building.uid),
        rotate: Some(0),
        x: Some(0),
        y: Some(0),
    }
    .encode(&mut data)
    .unwrap();
    let request = ClientPacket {
        sequence: 1,
        cmd_id: CmdId::UseBuildingCmd as i16,
        up_tag: 9,
        data,
    }
    .encode();
    dispatch_command(&mut ctx, request).await.unwrap();

    // 60002 is 放置1座建筑.
    let mut building_task = None;
    loop {
        match packets.try_recv().expect("the placement got no reply") {
            CommandPacket::Push {
                cmd_id: CmdId::UpdateTaskPushCmd,
                body,
                ..
            } => {
                let push = UpdateTaskPush::decode(&*body).unwrap();
                if let Some(task) = push.task_info.iter().find(|task| task.id == 60002) {
                    building_task = Some((task.progress, task.has_finished));
                }
            }
            CommandPacket::Push { .. } => {}
            CommandPacket::RawReply { cmd_id, .. } => panic!("unexpected raw reply {cmd_id}"),
            CommandPacket::Reply {
                cmd_id,
                result_code,
                up_tag,
                ..
            } => {
                assert_eq!(cmd_id, CmdId::UseBuildingCmd);
                assert_eq!(result_code, 0);
                assert_eq!(up_tag, 9);
                break;
            }
        }
    }
    assert_eq!(building_task, Some((1, true)));
}
