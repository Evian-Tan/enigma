//! End-to-end tests on captures built in memory.

use std::{
    fs,
    path::{Path, PathBuf},
};

use sonettobuf::{
    BeginRoundOper, BeginRoundReply, BeginRoundRequest, CardInfo, CardInfoPush, CmdId,
    EndFightPush, FightRound, prost::Message,
};

type Peer = ([u8; 4], u16);
const CLIENT: Peer = ([192, 168, 1, 10], 50123);
const SERVER: Peer = ([10, 0, 0, 5], 23301);
const SYN: u8 = 0x02;
const PSH: u8 = 0x08;
const ACK: u8 = 0x10;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("capture_decode_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn client_packet(sequence: i32, command: i16, up_tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = ((7 + body.len()) as u32).to_be_bytes().to_vec();
    out.extend(sequence.to_be_bytes());
    out.extend(command.to_be_bytes());
    out.push(up_tag);
    out.extend(body);
    out
}

fn server_packet(command: i16, result: u16, up_tag: u8, down_tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = ((6 + body.len()) as u32).to_be_bytes().to_vec();
    out.extend(command.to_be_bytes());
    out.extend(result.to_be_bytes());
    out.push(up_tag);
    out.push(down_tag);
    out.extend(body);
    out
}

/// An IPv4 packet carrying one TCP segment (checksums left at 0; the decoder ignores them).
fn ipv4_tcp(src: Peer, dst: Peer, seq: u32, flags: u8, payload: &[u8]) -> Vec<u8> {
    let mut ip = vec![0x45, 0];
    ip.extend(((40 + payload.len()) as u16).to_be_bytes());
    ip.extend([0, 0, 0x40, 0, 64, 6, 0, 0]);
    ip.extend(src.0);
    ip.extend(dst.0);
    ip.extend(src.1.to_be_bytes());
    ip.extend(dst.1.to_be_bytes());
    ip.extend(seq.to_be_bytes());
    ip.extend(0u32.to_be_bytes());
    ip.extend([5 << 4, flags]);
    ip.extend(65535u16.to_be_bytes());
    ip.extend([0, 0, 0, 0]);
    ip.extend(payload);
    ip
}

fn ethernet(ip: Vec<u8>) -> Vec<u8> {
    let mut frame = vec![2, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 2, 0x08, 0x00];
    frame.extend(ip);
    frame
}

/// A pcapng file with one Ethernet interface and one enhanced packet block per packet.
struct Pcapng {
    bytes: Vec<u8>,
    ts_micros: u64,
}

impl Pcapng {
    fn new() -> Self {
        let mut file = Pcapng {
            bytes: Vec::new(),
            ts_micros: 1_765_500_000_000_000,
        };
        let mut section = 0x1A2B_3C4Du32.to_le_bytes().to_vec();
        section.extend(1u16.to_le_bytes());
        section.extend(0u16.to_le_bytes());
        section.extend((-1i64).to_le_bytes());
        file.block(0x0A0D_0D0A, &section);
        let mut interface = 1u16.to_le_bytes().to_vec();
        interface.extend(0u16.to_le_bytes());
        interface.extend(0u32.to_le_bytes());
        file.block(1, &interface);
        file
    }

    fn block(&mut self, kind: u32, body: &[u8]) {
        let padded = (body.len() + 3) & !3;
        let length = (12 + padded) as u32;
        self.bytes.extend(kind.to_le_bytes());
        self.bytes.extend(length.to_le_bytes());
        self.bytes.extend(body);
        self.bytes.resize(self.bytes.len() + padded - body.len(), 0);
        self.bytes.extend(length.to_le_bytes());
    }

    fn packet(&mut self, data: &[u8]) {
        self.ts_micros += 1_000;
        let mut body = 0u32.to_le_bytes().to_vec();
        body.extend(((self.ts_micros >> 32) as u32).to_le_bytes());
        body.extend((self.ts_micros as u32).to_le_bytes());
        body.extend((data.len() as u32).to_le_bytes());
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        self.block(6, &body);
    }

    fn tcp(&mut self, from_client: bool, seq: u32, flags: u8, payload: &[u8]) {
        let (src, dst) = if from_client { (CLIENT, SERVER) } else { (SERVER, CLIENT) };
        self.packet(&ethernet(ipv4_tcp(src, dst, seq, flags, payload)));
    }
}

fn unknown_command() -> i16 {
    (i16::MIN..=i16::MAX)
        .rev()
        .find(|id| CmdId::try_from(i32::from(*id)).is_err())
        .expect("some command id is unused")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn all_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(all_files(&path));
        } else {
            files.push(path);
        }
    }
    files
}

fn read_json(path: PathBuf) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn read_as<T: serde::de::DeserializeOwned>(path: PathBuf) -> T {
    serde_json::from_value(read_json(path)).unwrap()
}

fn decode(name: &str, bytes: &[u8]) -> (PathBuf, PathBuf, String) {
    let dir = temp_dir(name);
    let capture = dir.join(format!("{name}.pcapng"));
    fs::write(&capture, bytes).unwrap();
    let out = dir.join("out");
    let summary = crate::run(&capture, &out, false).unwrap();
    (dir, out, summary)
}

#[test]
fn decodes_a_session_into_upstreams_timeline_layout() {
    let request = BeginRoundRequest {
        opers: vec![BeginRoundOper {
            oper_type: Some(2),
            param1: Some(3),
            to_id: Some(20_000_365),
            ..Default::default()
        }],
        ..Default::default()
    };
    let reply = BeginRoundReply {
        round: Some(FightRound {
            act_point: Some(3),
            is_finish: Some(false),
            ..Default::default()
        }),
    };
    let push = EndFightPush {
        is_record: Some(true),
        ..Default::default()
    };
    let cards = CardInfoPush {
        card_group: vec![CardInfo {
            uid: Some(7),
            skill_id: Some(31_100_111),
            area_red_or_blue: Some(2),
            ..Default::default()
        }],
        act_point: Some(4),
        ..Default::default()
    };

    let login = CmdId::LoginCmd as i16;
    let begin = CmdId::BeginRoundCmd as i16;
    let token = b"account=42;token=SECRET-TOKEN-123";
    let login_up = client_packet(1, login, 1, token);
    let begin_up = client_packet(2, begin, 2, &request.encode_to_vec());
    let (part_a, part_b) = begin_up.split_at(9);
    let login_down = server_packet(login, 0, 1, 255, b"\x01\x02\x03");
    let mut batch = server_packet(begin, 0, 2, 1, &reply.encode_to_vec());
    batch.extend(server_packet(
        CmdId::FightEndFightPushCmd as i16,
        0,
        0,
        2,
        &push.encode_to_vec(),
    ));
    let mut tail = server_packet(unknown_command(), 0, 0, 3, b"raw");
    tail.extend(server_packet(
        CmdId::CardInfoPushCmd as i16,
        0,
        0,
        4,
        &cards.encode_to_vec(),
    ));

    let (client_isn, server_isn) = (1_000u32, 5_000u32);
    let c_login = client_isn + 1;
    let c_begin = c_login + login_up.len() as u32;
    let s_login = server_isn + 1;
    let s_batch = s_login + login_down.len() as u32;
    let s_tail = s_batch + batch.len() as u32;

    let mut file = Pcapng::new();
    file.tcp(true, client_isn, SYN, &[]);
    file.tcp(false, server_isn, SYN | ACK, &[]);
    file.tcp(true, client_isn + 1, ACK, &[]);
    file.tcp(true, c_login, ACK | PSH, &login_up);
    file.tcp(false, s_login, ACK | PSH, &login_down);
    // The request arrives in two pieces, out of order, and the first piece is sent twice.
    file.tcp(true, c_begin + part_a.len() as u32, ACK | PSH, part_b);
    file.tcp(true, c_begin, ACK | PSH, part_a);
    file.tcp(true, c_begin, ACK | PSH, part_a);
    file.tcp(false, s_batch, ACK | PSH, &batch);
    file.tcp(false, s_tail, ACK | PSH, &tail);

    let (dir, out, summary) = decode("session", &file.bytes);
    let common = out.join("decoded/common");
    assert_eq!(
        names(&common),
        [
            "000001_LoginRequest.json",
            "000002_LoginReply.json",
            "000003_BeginRoundRequest.json",
            "000004_BeginRoundReply.json",
            "000005_EndFightPush.json",
            "000007_CardInfoPush.json",
        ]
    );
    assert_eq!(names(&out.join("decoded/undecoded")).len(), 1);
    assert_eq!(read_as::<BeginRoundRequest>(common.join("000003_BeginRoundRequest.json")), request);
    assert_eq!(read_as::<BeginRoundReply>(common.join("000004_BeginRoundReply.json")), reply);
    assert_eq!(read_as::<EndFightPush>(common.join("000005_EndFightPush.json")), push);
    assert_eq!(read_as::<CardInfoPush>(common.join("000007_CardInfoPush.json")), cards);
    let decoded_cards = read_json(common.join("000007_CardInfoPush.json"));
    assert_eq!(decoded_cards["cardGroup"][0]["areaRedOrBlue"], 2);
    assert_eq!(read_json(common.join("000001_LoginRequest.json")), serde_json::json!({}));
    // Unset fields are left out, as in upstream's captures, never written as null.
    for name in names(&common) {
        let text = fs::read_to_string(common.join(&name)).unwrap();
        assert!(!text.contains("null"), "{name} has a null field");
    }

    // The login token is not written anywhere.
    for path in all_files(&out) {
        let bytes = fs::read(&path).unwrap();
        assert!(
            !bytes.windows(12).any(|window| window == b"SECRET-TOKEN"),
            "{} holds the token",
            path.display()
        );
    }
    // Upstream's timeline rule: a 6-digit sequence, then a message name without underscores.
    for name in names(&common) {
        let (sequence, message) = name.strip_suffix(".json").unwrap().split_once('_').unwrap();
        assert!(sequence.len() == 6 && sequence.bytes().all(|b| b.is_ascii_digit()));
        assert!(!message.is_empty() && !message.contains('_'));
    }
    let index = fs::read_to_string(out.join("index.tsv")).unwrap();
    assert_eq!(index.lines().count(), 1 + 7);
    assert!(summary.contains("1 TCP, 1 of them game connections"), "{summary}");
    assert!(summary.contains("unknown commands:     1"), "{summary}");

    let capture = dir.join("session.pcapng");
    assert!(crate::run(&capture, &out, false).is_err(), "output is not replaced without --force");
    crate::run(&capture, &out, true).unwrap();
    assert_eq!(names(&common).len(), 6);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn reads_a_connection_opened_before_the_capture_the_right_way_round() {
    // The server speaks first in the capture, so the stream tracker takes it for
    // the client. The client's sequence numbers put a known command where a
    // reply keeps its own, so a few requests also read as replies; the reading
    // that frames everything has to win.
    let time = CmdId::GetServerTimeCmd as i16;
    let reply = sonettobuf::GetServerTimeReply {
        server_time: Some(1_797_141_306_904),
        offset_time: Some(-18_000_000),
    }
    .encode_to_vec();
    let mut down = Vec::new();
    for tag in 0..8u8 {
        down.extend(server_packet(time, 0, 0, tag, &reply));
    }
    let mut up = Vec::new();
    for n in 0..4 {
        up.extend(client_packet((i32::from(time) << 16) | n, time, 0, &[]));
    }
    let half = down.len() / 2;
    let mut file = Pcapng::new();
    file.tcp(false, 900_000, ACK | PSH, &down[..half]);
    file.tcp(true, 400_000, ACK | PSH, &up);
    file.tcp(false, 900_000 + half as u32, ACK | PSH, &down[half..]);

    let (dir, out, summary) = decode("opened_before", &file.bytes);
    let common = names(&out.join("decoded/common"));
    let count = |suffix: &str| common.iter().filter(|name| name.ends_with(suffix)).count();
    assert_eq!(count("_GetServerTimeRequest.json"), 4, "{summary}");
    assert_eq!(count("_GetServerTimeReply.json"), 8, "{summary}");
    assert!(summary.contains("0 bytes skipped in 0 resyncs"), "{summary}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn keeps_runs_of_commands_missing_from_the_protocol() {
    // Shaped on the 4.0 client's order on 12-17 (official-20261217-1046-4.0-login): two new
    // commands back to back at login, five of one with a GetServerTime after every one or three,
    // then one and two of another around single GetServerTimes, whose replies run to 1 KB. Those
    // ids (32001, 15010, 13387, 12115, -327) are in the 4.0 protocol now, so ids it still lacks
    // stand in for them. No packet may be lost.
    let time = CmdId::GetServerTimeCmd as i16;
    let reply = sonettobuf::GetServerTimeReply {
        server_time: Some(1_797_522_457_668),
        offset_time: Some(-18_000_000),
    }
    .encode_to_vec();
    let act = [0x08, 0xc5, 0x6d, 0x10, 0x01];
    let ids = [0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01];
    let up_order: &[(i16, &[u8])] = &[
        (time, &[]),
        (time, &[]),
        (time, &[]),
        (32001, &[]),
        (32002, &[]),
        (time, &[]),
        (32003, &act),
        (time, &[]),
        (32003, &act),
        (32003, &act),
        (32003, &act),
        (time, &[]),
        (32003, &act),
        (time, &[]),
        (time, &[]),
        (32004, &[]),
        (time, &[]),
        (-32001, &ids),
        (-32001, &ids),
        (time, &[]),
        (time, &[]),
    ];
    let (big, bigger, biggest) = (vec![0x5a; 528], vec![0x5b; 1022], vec![0x5c; 1284]);
    let down_order: &[(i16, &[u8])] = &[
        (time, &reply),
        (time, &reply),
        (time, &reply),
        (32001, &[]),
        (32002, &[0x0a, 0x00]),
        (time, &reply),
        (32004, &big),
        (time, &reply),
        (-32001, &bigger),
        (-32001, &biggest),
        (time, &reply),
        (time, &reply),
    ];
    // A stream has to open with three known packets to be taken for a game connection.
    let mut up = Vec::new();
    for (n, (command, body)) in up_order.iter().enumerate() {
        up.extend(client_packet(n as i32, *command, n as u8, body));
    }
    let mut down = Vec::new();
    for (n, (command, body)) in down_order.iter().enumerate() {
        down.extend(server_packet(*command, 0, n as u8, n as u8, body));
    }
    let mut file = Pcapng::new();
    file.tcp(true, 50, SYN, &[]);
    file.tcp(false, 70, SYN | ACK, &[]);
    file.tcp(true, 51, ACK | PSH, &up);
    file.tcp(false, 71, ACK | PSH, &down);

    let (dir, out, summary) = decode("unknown_runs", &file.bytes);
    let common = names(&out.join("decoded/common"));
    let count = |suffix: &str| common.iter().filter(|name| name.ends_with(suffix)).count();
    assert_eq!(count("_GetServerTimeRequest.json"), 11, "{summary}");
    assert_eq!(count("_GetServerTimeReply.json"), 7, "{summary}");
    assert!(summary.contains("unknown commands:     15"), "{summary}");
    assert!(
        summary.contains("client -> server: 21 packets, 10 with unknown commands, 0 bytes skipped in 0 resyncs"),
        "{summary}"
    );
    assert!(
        summary.contains("server -> client: 12 packets, 5 with unknown commands, 0 bytes skipped in 0 resyncs"),
        "{summary}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn starts_in_the_middle_of_a_stream_and_resyncs() {
    let cards = CardInfoPush {
        act_point: Some(1),
        ..Default::default()
    };
    let packet = server_packet(CmdId::CardInfoPushCmd as i16, 0, 0, 1, &cards.encode_to_vec());
    // The capture begins with the last 5 bytes of a packet sent before it started.
    let mut data = packet[packet.len() - 5..].to_vec();
    for _ in 0..3 {
        data.extend(&packet);
    }
    let mut file = Pcapng::new();
    file.tcp(false, 777_000, ACK | PSH, &data);

    let (dir, out, summary) = decode("midstream", &file.bytes);
    assert_eq!(names(&out.join("decoded/common")).len(), 3);
    assert!(summary.contains("started after"), "{summary}");
    assert!(summary.contains("5 bytes skipped in 1 resyncs"), "{summary}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn continues_after_data_the_capture_missed() {
    let push = |act_point| {
        let body = CardInfoPush {
            act_point: Some(act_point),
            ..Default::default()
        }
        .encode_to_vec();
        server_packet(CmdId::CardInfoPushCmd as i16, 0, 0, act_point as u8, &body)
    };
    let (first, second, third, fourth) = (push(1), push(2), push(3), push(4));
    let half = second.len() / 2;
    let mut rest = second[half..].to_vec();
    rest.extend(&third);
    rest.extend(&fourth);

    let isn = 9_000u32;
    let mut file = Pcapng::new();
    file.tcp(true, 100, SYN, &[]);
    file.tcp(false, isn, SYN | ACK, &[]);
    file.tcp(false, isn + 1, ACK | PSH, &first);
    // The segment with the first half of `second` is missing from the capture.
    file.tcp(false, isn + 1 + (first.len() + half) as u32, ACK | PSH, &rest);

    let (dir, out, summary) = decode("gap", &file.bytes);
    let common = out.join("decoded/common");
    let points: Vec<i64> = names(&common)
        .into_iter()
        .map(|name| read_json(common.join(name))["actPoint"].as_i64().unwrap())
        .collect();
    assert_eq!(points, [1, 3, 4]);
    assert!(summary.contains(&format!("{half} bytes were not captured")), "{summary}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn reads_classic_pcap_from_the_loopback_adapter() {
    let mut bytes = 0xA1B2_C3D4u32.to_le_bytes().to_vec();
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(4u16.to_le_bytes());
    bytes.extend(0i32.to_le_bytes());
    bytes.extend(0u32.to_le_bytes());
    bytes.extend(65_535u32.to_le_bytes());
    bytes.extend(0u32.to_le_bytes()); // linktype 0: BSD loopback
    let mut record = |secs: u32, ip: Vec<u8>| {
        let mut data = 2u32.to_le_bytes().to_vec(); // address family: IPv4
        data.extend(ip);
        bytes.extend(secs.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
    };
    let local: Peer = ([127, 0, 0, 1], 61_000);
    let game: Peer = ([127, 0, 0, 1], 23_301);
    let request = BeginRoundRequest {
        auto_oper: Some(true),
        ..Default::default()
    };
    let up = client_packet(5, CmdId::BeginRoundCmd as i16, 9, &request.encode_to_vec());
    record(100, ipv4_tcp(local, game, 10, SYN, &[]));
    record(101, ipv4_tcp(local, game, 11, ACK | PSH, &up));

    let dir = temp_dir("loopback");
    let capture = dir.join("loopback.pcap");
    fs::write(&capture, &bytes).unwrap();
    let out = dir.join("out");
    crate::run(&capture, &out, false).unwrap();
    let common = out.join("decoded/common");
    assert_eq!(names(&common), ["000001_BeginRoundRequest.json"]);
    assert_eq!(read_as::<BeginRoundRequest>(common.join("000001_BeginRoundRequest.json")), request);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn empty_packets_decode_to_empty_messages_or_count_as_empty() {
    // GetServerTimeRequest has no fields; ReconnectCmd has no message type at all.
    assert_eq!(
        crate::registry::message_names("GetServerTimeCmd"),
        (Some("GetServerTimeRequest"), Some("GetServerTimeReply"))
    );
    assert_eq!(crate::registry::message_names("ReconnectCmd"), (None, None));
    let time = CmdId::GetServerTimeCmd as i16;
    let reconnect = CmdId::ReconnectCmd as i16;
    let mut up = client_packet(1, time, 1, &[]);
    up.extend(client_packet(2, reconnect, 2, &[]));
    let mut down = server_packet(time, 0, 1, 1, &[]);
    down.extend(server_packet(reconnect, 0, 2, 2, &[]));
    let mut file = Pcapng::new();
    file.tcp(true, 50, SYN, &[]);
    file.tcp(false, 70, SYN | ACK, &[]);
    file.tcp(true, 51, ACK | PSH, &up);
    file.tcp(false, 71, ACK | PSH, &down);

    let (dir, out, summary) = decode("empty", &file.bytes);
    assert_eq!(
        names(&out.join("decoded/common")),
        ["000001_GetServerTimeRequest.json", "000003_GetServerTimeReply.json"]
    );
    assert!(names(&out.join("decoded/undecoded")).is_empty());
    assert!(summary.contains("empty, no type needed: 2"), "{summary}");
    assert!(!summary.contains("warnings:"), "{summary}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compressed_fight_steps_are_expanded_into_a_readable_copy() {
    use sonettobuf::{ActEffect, FightStep};
    let steps = vec![
        FightStep {
            act_type: Some(1),
            from_id: Some(20),
            act_effect: vec![ActEffect {
                effect_type: Some(303),
                target_id: Some(20),
                ..Default::default()
            }],
            ..Default::default()
        },
        FightStep {
            act_type: Some(2),
            act_id: Some(31_100_134),
            ..Default::default()
        },
    ];
    let reply = BeginRoundReply {
        round: Some(FightRound {
            fight_step_bytes: Some(crate::steps::compress_steps(&steps)),
            total_step: Some(2),
            ..Default::default()
        }),
    };
    let begin = CmdId::BeginRoundCmd as i16;
    let mut file = Pcapng::new();
    file.tcp(true, 10, SYN, &[]);
    file.tcp(false, 20, SYN | ACK, &[]);
    file.tcp(false, 21, ACK | PSH, &server_packet(begin, 0, 1, 1, &reply.encode_to_vec()));

    let (dir, out, summary) = decode("steps", &file.bytes);
    let raw = read_json(out.join("decoded/common/000001_BeginRoundReply.json"));
    assert!(raw["round"]["fightStepBytes"].is_array(), "the upstream-layout copy stays as captured");
    let expanded = read_json(out.join("decoded/expanded/000001_BeginRoundReply.json"));
    assert_eq!(
        serde_json::from_value::<Vec<FightStep>>(expanded["round"]["fightStep"].clone()).unwrap(),
        steps
    );
    assert!(expanded["round"].get("fightStepBytes").is_none());
    assert_eq!(expanded["round"]["fightStep"][0]["actEffect"][0]["effectType"], 303);
    assert!(summary.contains("fight steps expanded: 1"), "{summary}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn other_tcp_traffic_is_not_taken_for_a_game_connection() {
    // A DNS-over-TCP exchange whose reply happens to end with bytes shaped like one game packet.
    let dns: Peer = ([192, 168, 1, 1], 53);
    let resolver: Peer = ([192, 168, 1, 10], 5156);
    let query = [0x00, 0x1C, 0x12, 0x34, 0x01, 0x00, 0x00, 0x01];
    let mut answer = vec![0x00, 0x4E, 0x12, 0x34, 0x81, 0x80, 0x00, 0x01, 0x00, 0x02];
    answer.extend(server_packet(CmdId::ForceLogoutCmd as i16, 41_631, 0, 0, &[7; 22]));
    let mut file = Pcapng::new();
    file.packet(&ethernet(ipv4_tcp(resolver, dns, 300, SYN, &[])));
    file.packet(&ethernet(ipv4_tcp(dns, resolver, 800, SYN | ACK, &[])));
    file.packet(&ethernet(ipv4_tcp(resolver, dns, 301, ACK | PSH, &query)));
    file.packet(&ethernet(ipv4_tcp(dns, resolver, 801, ACK | PSH, &answer)));

    let (dir, out, summary) = decode("dns", &file.bytes);
    assert!(summary.contains("1 TCP, 0 of them game connections"), "{summary}");
    assert!(names(&out.join("decoded/common")).is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn maps_commands_to_message_types() {
    use crate::registry::{MAPPING_STATS, message_names};
    assert_eq!(
        message_names("BeginRoundCmd"),
        (Some("BeginRoundRequest"), Some("BeginRoundReply"))
    );
    assert_eq!(message_names("FightEndFightPushCmd"), (None, Some("EndFightPush")));
    assert_eq!(message_names("CardInfoPushCmd"), (None, Some("CardInfoPush")));
    // The official protocol misspells a few request names, and the command repeats them.
    assert_eq!(
        message_names("GetBlockPackageInfoRequsetCmd"),
        (Some("GetBlockPackageInfoRequset"), Some("GetBlockPackageInfoReply"))
    );
    assert_eq!(
        message_names("RecordDialogInfoCmd"),
        (Some("RecordDialogInfoRequest"), Some("RecordDialogInfoReplay"))
    );
    let (exact, by_suffix, unmapped) = MAPPING_STATS;
    eprintln!("mapping: {exact} exact, {by_suffix} by suffix, {unmapped} unmapped");
    eprintln!("unmapped: {:?}", crate::registry::UNMAPPED);
    assert!(exact + by_suffix > unmapped);
}
