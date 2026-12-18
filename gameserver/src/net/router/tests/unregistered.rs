use super::*;

/// Requests the official 4.0 client sent for command ids the 3.9 protocol does
/// not list (capture official-20261217-1046-4.0-login), with the reply each one
/// must get here.
const NEW_CLIENT_COMMANDS: &[(i16, &[u8], &[u8])] = &[
    (-2079, &[], &[]),
    (12557, &[], &[0x08, 0x00]),
    (17304, &[0x08, 0xc5, 0x6d], &[0x08, 0xc5, 0x6d]),
    (22890, &[], &[]),
    (15010, &[], &[0x0a, 0x00]),
    (13387, &[0x08, 0xc5, 0x6d, 0x10, 0x01], &[]),
    (12115, &[], &[]),
    (
        -327,
        &[
            0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x10, 0xfe, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        ],
        &[],
    ),
    (-9565, b"\x0a\x02{}", &[]),
];

#[tokio::test]
async fn unregistered_commands_get_a_reply_and_keep_the_connection() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(4);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(515, PlayerState::new(515, 0)));

    for (index, &(raw_cmd_id, request_body, expected_body)) in
        NEW_CLIENT_COMMANDS.iter().enumerate()
    {
        assert!(
            CmdId::try_from(raw_cmd_id as i32).is_err(),
            "{raw_cmd_id} is listed now; route it to a handler instead"
        );
        let up_tag = 20 + index as u8;
        let request = ClientPacket {
            sequence: index as i32,
            cmd_id: raw_cmd_id,
            up_tag,
            data: request_body.to_vec(),
        }
        .encode();

        dispatch_command(&mut ctx, request).await.unwrap();

        let CommandPacket::RawReply {
            cmd_id,
            body,
            result_code,
            up_tag: reply_up_tag,
            ..
        } = packets.try_recv().unwrap()
        else {
            panic!("{raw_cmd_id} did not get a raw reply");
        };
        assert_eq!(cmd_id, raw_cmd_id);
        assert_eq!(result_code, 0, "{raw_cmd_id}");
        assert_eq!(reply_up_tag, up_tag, "{raw_cmd_id}");
        assert_eq!(body, expected_body, "{raw_cmd_id}");
        assert!(packets.try_recv().is_err(), "{raw_cmd_id} sent more than its reply");
        assert!(!ctx.should_disconnect(), "{raw_cmd_id} dropped the client");
    }
}
