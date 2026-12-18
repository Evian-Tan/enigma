//! Splits reassembled byte streams into game packets.
//!
//! Layout (gameserver/src/net/packet/mod.rs, all big-endian):
//! - client → server: u32 length (excluding itself), i32 sequence, i16 command, u8 up tag, body
//! - server → client: u32 length (excluding itself), i16 command, u16 result, u8 up tag,
//!   u8 down tag, body

use crate::{
    registry,
    stream::{Connection, Direction, Run},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Client,
    Server,
}

impl Side {
    fn header_len(self) -> usize {
        match self {
            Side::Client => 11,
            Side::Server => 10,
        }
    }

    fn command_at(self) -> usize {
        match self {
            Side::Client => 8,
            Side::Server => 4,
        }
    }
}

pub struct Frame {
    pub connection: usize,
    pub side: Side,
    pub ts_nanos: u64,
    /// Offset of the packet in its direction's byte stream.
    pub offset: u64,
    pub cmd_id: i16,
    pub sequence: Option<i32>,
    pub result_code: Option<u16>,
    pub up_tag: u8,
    pub down_tag: Option<u8>,
    pub body: Vec<u8>,
}

#[derive(Default)]
pub struct SideStats {
    pub packets: usize,
    pub unknown_commands: usize,
    pub skipped_bytes: u64,
    pub resyncs: usize,
    /// Bytes of a last packet that the capture cut off.
    pub truncated_tail: u64,
}

pub struct GameConnection {
    pub id: usize,
    /// The client and server sides were swapped after looking at the data.
    pub swapped: bool,
    pub client: SideStats,
    pub server: SideStats,
}

pub struct Extraction {
    /// Every packet of every game connection, in time order.
    pub frames: Vec<Frame>,
    pub game: Vec<GameConnection>,
}

const MAX_PACKET: usize = 32 << 20;
/// How far into a stretch of data to look for the first packet boundary.
const SCAN_LIMIT: usize = 1 << 20;
/// How many packets to look ahead, past one whose command our protocol lacks, for known ones.
const LOOKAHEAD: usize = 16;

pub fn extract(connections: &[Connection]) -> Extraction {
    let mut frames = Vec::new();
    let mut game = Vec::new();
    for connection in connections {
        let Some(swapped) = orientation(connection) else {
            continue;
        };
        let (up, down) = if swapped {
            (&connection.downstream, &connection.upstream)
        } else {
            (&connection.upstream, &connection.downstream)
        };
        let mut client = SideStats::default();
        let mut server = SideStats::default();
        for run in &up.runs {
            split(connection.id, run, Side::Client, &mut frames, &mut client);
        }
        for run in &down.runs {
            split(connection.id, run, Side::Server, &mut frames, &mut server);
        }
        game.push(GameConnection {
            id: connection.id,
            swapped,
            client,
            server,
        });
    }
    frames.sort_by_key(|f| (f.ts_nanos, f.side == Side::Server, f.connection, f.offset));
    Extraction { frames, game }
}

/// Some(false) for a game connection as detected, Some(true) when the data only parses with
/// the sides swapped (possible when the capture missed the handshake), None otherwise.
fn orientation(connection: &Connection) -> Option<bool> {
    let parses = |direction: &Direction, side: Side| {
        direction
            .runs
            .iter()
            .take(3)
            .any(|run| looks_like_game(run, side, connection.handshake_seen))
    };
    let as_seen =
        parses(&connection.upstream, Side::Client) || parses(&connection.downstream, Side::Server);
    if connection.handshake_seen {
        return as_seen.then_some(false);
    }
    let swapped = parses(&connection.downstream, Side::Client)
        || parses(&connection.upstream, Side::Server);
    match (as_seen, swapped) {
        (false, false) => None,
        (true, false) => Some(false),
        (false, true) => Some(true),
        // Without the handshake a few packets can read either way (a connection
        // opened before the capture once came out as 6 packets the wrong way
        // round), so keep the reading that frames more of the data.
        (true, true) => Some(framed(connection, true) > framed(connection, false)),
    }
}

/// How many packets the connection splits into, read as seen or swapped.
fn framed(connection: &Connection, swapped: bool) -> usize {
    let (up, down) = if swapped {
        (&connection.downstream, &connection.upstream)
    } else {
        (&connection.upstream, &connection.downstream)
    };
    let mut frames = Vec::new();
    let mut stats = SideStats::default();
    for run in &up.runs {
        split(connection.id, run, Side::Client, &mut frames, &mut stats);
    }
    for run in &down.runs {
        split(connection.id, run, Side::Server, &mut frames, &mut stats);
    }
    frames.len()
}

/// Total length and command of the packet at `pos`, if its header is plausible.
fn header(data: &[u8], pos: usize, side: Side) -> Option<(usize, i16)> {
    let length = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
    if length + 4 < side.header_len() || length > MAX_PACKET {
        return None;
    }
    let at = pos + side.command_at();
    let command = i16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?);
    Some((length + 4, command))
}

fn known(command: i16) -> bool {
    registry::command_name(command).is_some()
}

/// Whether packets with known commands start at `pos` and chain together: `need` of them in a
/// row, or fewer that end exactly at the end of the data.
fn chains(data: &[u8], mut pos: usize, side: Side, need: usize) -> bool {
    for _ in 0..need {
        let Some((total, command)) = header(data, pos, side) else {
            return false;
        };
        if !known(command) || pos + total > data.len() {
            return false;
        }
        pos += total;
        if pos == data.len() {
            return true;
        }
    }
    true
}

/// Whether the packets from `pos` line up: whole packets with plausible headers, back to back,
/// until two of them carry known commands or the data ends. Commands missing from our protocol
/// come in runs and between single known packets (the 4.0 client sent five of them with a
/// GetServerTime after every one or three), so they do not break the walk.
fn lines_up(data: &[u8], mut pos: usize, side: Side) -> bool {
    let mut known_seen = 0;
    for _ in 0..LOOKAHEAD {
        if pos == data.len() {
            return true;
        }
        let Some((total, command)) = header(data, pos, side) else {
            return false;
        };
        if pos + total > data.len() {
            return false;
        }
        if known(command) {
            known_seen += 1;
            if known_seen == 2 {
                return true;
            }
        }
        pos += total;
    }
    false
}

/// Stricter than splitting, because a capture holds hundreds of other connections: a stream
/// whose start is in the capture must begin with a game packet, and anything else needs three
/// whole packets in a row. (A DNS-over-TCP reply once passed the looser test.)
fn looks_like_game(run: &Run, side: Side, handshake_seen: bool) -> bool {
    if handshake_seen && run.start == 0 {
        return chains(&run.data, 0, side, 2);
    }
    let data = &run.data;
    (0..data.len().min(SCAN_LIMIT)).any(|start| whole_packets(data, start, side, 3))
}

/// `need` complete packets with known commands in a row, starting at `pos`.
fn whole_packets(data: &[u8], mut pos: usize, side: Side, need: usize) -> bool {
    for _ in 0..need {
        match header(data, pos, side) {
            Some((total, command)) if known(command) && pos + total <= data.len() => pos += total,
            _ => return false,
        }
    }
    true
}

fn first_boundary(data: &[u8], side: Side) -> Option<usize> {
    if chains(data, 0, side, 3) {
        return Some(0);
    }
    resync(data, 1, side)
}

fn resync(data: &[u8], from: usize, side: Side) -> Option<usize> {
    (from..data.len().min(from.saturating_add(SCAN_LIMIT))).find(|&start| chains(data, start, side, 3))
}

fn split(connection: usize, run: &Run, side: Side, frames: &mut Vec<Frame>, stats: &mut SideStats) {
    let data = &run.data;
    let Some(mut pos) = first_boundary(data, side) else {
        match header(data, 0, side) {
            Some((total, command)) if known(command) && total > data.len() => {
                stats.truncated_tail += data.len() as u64;
            }
            _ => stats.skipped_bytes += data.len() as u64,
        }
        return;
    };
    if pos > 0 {
        stats.skipped_bytes += pos as u64;
        stats.resyncs += 1;
    }
    while pos < data.len() {
        let parsed = header(data, pos, side);
        if let Some((total, command)) = parsed {
            if pos + total > data.len() {
                if known(command) {
                    stats.truncated_tail += (data.len() - pos) as u64;
                } else {
                    stats.skipped_bytes += (data.len() - pos) as u64;
                }
                return;
            }
            // A command missing from our protocol still counts when the packets after it line up.
            let next = pos + total;
            if known(command) || lines_up(data, next, side) {
                if !known(command) {
                    stats.unknown_commands += 1;
                }
                frames.push(frame(connection, run, side, pos, total));
                stats.packets += 1;
                pos = next;
                continue;
            }
        }
        match resync(data, pos + 1, side) {
            Some(next) => {
                stats.skipped_bytes += (next - pos) as u64;
                stats.resyncs += 1;
                pos = next;
            }
            None => {
                stats.skipped_bytes += (data.len() - pos) as u64;
                return;
            }
        }
    }
}

fn frame(connection: usize, run: &Run, side: Side, pos: usize, total: usize) -> Frame {
    let bytes = &run.data[pos..pos + total];
    let i16_at = |at: usize| i16::from_be_bytes([bytes[at], bytes[at + 1]]);
    let (sequence, result_code, down_tag) = match side {
        Side::Client => (
            Some(i32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]])),
            None,
            None,
        ),
        Side::Server => (None, Some(u16::from_be_bytes([bytes[6], bytes[7]])), Some(bytes[9])),
    };
    Frame {
        connection,
        side,
        ts_nanos: run.completed_at(pos..pos + total),
        offset: run.start + pos as u64,
        cmd_id: i16_at(side.command_at()),
        sequence,
        result_code,
        up_tag: match side {
            Side::Client => bytes[10],
            Side::Server => bytes[8],
        },
        down_tag,
        body: bytes[side.header_len()..].to_vec(),
    }
}
