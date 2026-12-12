//! Groups TCP segments into connections and reassembles each direction.

use std::collections::HashMap;

use crate::net::{ACK, Endpoint, SYN, Segment};

pub struct Connection {
    pub id: usize,
    pub client: Endpoint,
    pub server: Endpoint,
    /// The client's SYN is in the capture, so the client side is certain.
    pub handshake_seen: bool,
    /// Client → server.
    pub upstream: Direction,
    /// Server → client.
    pub downstream: Direction,
}

#[derive(Default)]
pub struct Direction {
    /// Contiguous stretches of the byte stream; more than one means data is missing between.
    pub runs: Vec<Run>,
    /// Bytes the capture does not have between (or before) the runs.
    pub missing_bytes: u64,
    pub bytes: u64,
}

pub struct Run {
    /// Offset of the first byte in the direction's byte stream.
    pub start: u64,
    pub data: Vec<u8>,
    /// (offset in `data`, capture time) for each piece appended, in offset order.
    times: Vec<(usize, u64)>,
}

impl Run {
    /// When the bytes `range` had all arrived: the latest capture time of the pieces covering
    /// them (pieces can arrive out of order).
    pub fn completed_at(&self, range: std::ops::Range<usize>) -> u64 {
        let first = self.times.partition_point(|(start, _)| *start <= range.start);
        let last = self
            .times
            .partition_point(|(start, _)| *start < range.end.max(range.start + 1));
        self.times[first.saturating_sub(1)..last.max(first)]
            .iter()
            .map(|(_, ts)| *ts)
            .max()
            .unwrap_or(0)
    }
}

pub fn assemble(segments: Vec<Segment>) -> Vec<Connection> {
    struct Pending {
        a: Endpoint,
        b: Endpoint,
        segments: Vec<Segment>,
        has_payload: bool,
    }
    let mut pending: Vec<Pending> = Vec::new();
    let mut current: HashMap<(Endpoint, Endpoint), usize> = HashMap::new();
    for segment in segments {
        let key = if segment.src <= segment.dst {
            (segment.src, segment.dst)
        } else {
            (segment.dst, segment.src)
        };
        let fresh_syn = segment.flags & SYN != 0 && segment.flags & ACK == 0;
        let index = match current.get(&key) {
            // A new SYN on a pair that already carried data is a new connection (port reuse).
            Some(&index) if !(fresh_syn && pending[index].has_payload) => index,
            _ => {
                pending.push(Pending {
                    a: key.0,
                    b: key.1,
                    segments: Vec::new(),
                    has_payload: false,
                });
                current.insert(key, pending.len() - 1);
                pending.len() - 1
            }
        };
        pending[index].has_payload |= !segment.payload.is_empty();
        pending[index].segments.push(segment);
    }
    pending
        .into_iter()
        .enumerate()
        .map(|(index, pending)| build(index + 1, pending.a, pending.b, pending.segments))
        .collect()
}

fn build(id: usize, a: Endpoint, b: Endpoint, segments: Vec<Segment>) -> Connection {
    let syn_from = segments
        .iter()
        .find(|s| s.flags & SYN != 0 && s.flags & ACK == 0)
        .map(|s| s.src);
    let syn_ack_from = segments
        .iter()
        .find(|s| s.flags & SYN != 0 && s.flags & ACK != 0)
        .map(|s| s.src);
    let other = |end: Endpoint| if end == a { b } else { a };
    let client = syn_from
        .or_else(|| syn_ack_from.map(other))
        // Without a handshake, the client usually has the higher (ephemeral) port.
        .unwrap_or_else(|| match a.port.cmp(&b.port) {
            std::cmp::Ordering::Greater => a,
            std::cmp::Ordering::Less => b,
            std::cmp::Ordering::Equal => segments[0].src,
        });
    let server = other(client);

    let (mut up, mut down) = (Vec::new(), Vec::new());
    let (mut up_syn, mut down_syn) = (None, None);
    for segment in segments {
        let towards_server = segment.src == client;
        if segment.flags & SYN != 0 {
            if towards_server {
                up_syn = Some(segment.seq);
            } else {
                down_syn = Some(segment.seq);
            }
        }
        if segment.payload.is_empty() {
            continue;
        }
        if towards_server {
            up.push(segment);
        } else {
            down.push(segment);
        }
    }
    Connection {
        id,
        client,
        server,
        handshake_seen: syn_from.is_some(),
        upstream: reassemble(up, up_syn),
        downstream: reassemble(down, down_syn),
    }
}

fn reassemble(segments: Vec<Segment>, syn: Option<u32>) -> Direction {
    let mut direction = Direction::default();
    let Some(first) = segments.first() else {
        return direction;
    };
    // Stream offset 0 is the byte after the SYN, or else the earliest sequence number seen.
    let base = match syn {
        Some(initial) => initial.wrapping_add(1),
        None => {
            let reference = first.seq;
            let earliest = segments
                .iter()
                .map(|s| s.seq.wrapping_sub(reference) as i32)
                .min()
                .unwrap_or(0);
            reference.wrapping_add(earliest as u32)
        }
    };
    let mut pieces: Vec<(u64, u64, Vec<u8>)> = segments
        .into_iter()
        .filter_map(|s| {
            let offset = s.seq.wrapping_sub(base);
            (offset < 0x8000_0000).then_some((u64::from(offset), s.ts_nanos, s.payload))
        })
        .collect();
    pieces.sort_by_key(|(offset, ts, _)| (*offset, *ts));

    let mut expected = syn.map(|_| 0u64);
    let mut run: Option<Run> = None;
    for (offset, ts, payload) in pieces {
        if let Some(current) = run.as_mut() {
            let end = current.start + current.data.len() as u64;
            if offset <= end {
                let skip = (end - offset) as usize;
                if skip < payload.len() {
                    current.times.push((current.data.len(), ts));
                    current.data.extend_from_slice(&payload[skip..]);
                }
                continue;
            }
            expected = Some(end);
            direction.runs.extend(run.take());
        }
        if let Some(expected) = expected {
            direction.missing_bytes += offset.saturating_sub(expected);
        }
        run = Some(Run {
            start: offset,
            data: payload,
            times: vec![(0, ts)],
        });
    }
    direction.runs.extend(run);
    direction.bytes = direction.runs.iter().map(|r| r.data.len() as u64).sum();
    direction
}
