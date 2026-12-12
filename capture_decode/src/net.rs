//! Link, IP and TCP headers: turns captured packets into TCP segments.

use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use crate::capture::Packet;

pub const SYN: u8 = 0x02;
pub const ACK: u8 = 0x10;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Endpoint {
    pub ip: IpAddr,
    pub port: u16,
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.ip {
            IpAddr::V4(ip) => write!(f, "{ip}:{}", self.port),
            IpAddr::V6(ip) => write!(f, "[{ip}]:{}", self.port),
        }
    }
}

pub struct Segment {
    pub ts_nanos: u64,
    pub src: Endpoint,
    pub dst: Endpoint,
    pub seq: u32,
    pub flags: u8,
    pub payload: Vec<u8>,
}

pub fn parse(packet: &Packet) -> Option<Segment> {
    let ip = link_payload(packet.linktype, &packet.data)?;
    let (src, dst, tcp) = ip_payload(ip)?;
    let header = usize::from(tcp.get(12)? >> 4) * 4;
    if header < 20 {
        return None;
    }
    let port = |at: usize| Some(u16::from_be_bytes(tcp.get(at..at + 2)?.try_into().ok()?));
    Some(Segment {
        ts_nanos: packet.ts_nanos,
        src: Endpoint { ip: src, port: port(0)? },
        dst: Endpoint { ip: dst, port: port(2)? },
        seq: u32::from_be_bytes(tcp.get(4..8)?.try_into().ok()?),
        flags: *tcp.get(13)?,
        payload: tcp.get(header..)?.to_vec(),
    })
}

fn link_payload(linktype: u32, data: &[u8]) -> Option<&[u8]> {
    match linktype {
        // Ethernet, with any 802.1Q / 802.1ad tags.
        1 => {
            let mut at = 12;
            let mut ethertype = u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?);
            while matches!(ethertype, 0x8100 | 0x88A8) {
                at += 4;
                ethertype = u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?);
            }
            matches!(ethertype, 0x0800 | 0x86DD).then(|| data.get(at + 2..))?
        }
        // BSD loopback (Npcap's loopback adapter): a 4-byte address family.
        0 => data.get(4..),
        // Raw IP.
        12 | 14 | 101 | 228 | 229 => Some(data),
        // Linux cooked capture v1 and v2.
        113 => data.get(16..),
        276 => data.get(20..),
        _ => None,
    }
}

/// Source, destination and the TCP part of an IP packet (fragments are skipped).
fn ip_payload(ip: &[u8]) -> Option<(IpAddr, IpAddr, &[u8])> {
    match ip.first()? >> 4 {
        4 => {
            let header = usize::from(ip[0] & 0x0F) * 4;
            let fragment = u16::from_be_bytes(ip.get(6..8)?.try_into().ok()?);
            if header < 20 || *ip.get(9)? != 6 || fragment & 0x3FFF != 0 {
                return None;
            }
            // A total length of 0 appears with segmentation offload; trust the capture then.
            let total = usize::from(u16::from_be_bytes(ip.get(2..4)?.try_into().ok()?));
            let end = if total == 0 { ip.len() } else { total.min(ip.len()) };
            let src: [u8; 4] = ip.get(12..16)?.try_into().ok()?;
            let dst: [u8; 4] = ip.get(16..20)?.try_into().ok()?;
            Some((
                IpAddr::V4(Ipv4Addr::from(src)),
                IpAddr::V4(Ipv4Addr::from(dst)),
                ip.get(header..end)?,
            ))
        }
        6 => {
            let length = usize::from(u16::from_be_bytes(ip.get(4..6)?.try_into().ok()?));
            let end = if length == 0 { ip.len() } else { (40 + length).min(ip.len()) };
            let src: [u8; 16] = ip.get(8..24)?.try_into().ok()?;
            let dst: [u8; 16] = ip.get(24..40)?.try_into().ok()?;
            let mut next = *ip.get(6)?;
            let mut at = 40;
            loop {
                match next {
                    6 => break,
                    // Hop-by-hop, routing and destination options.
                    0 | 43 | 60 => {
                        next = *ip.get(at)?;
                        at += (usize::from(*ip.get(at + 1)?) + 1) * 8;
                    }
                    // Fragment header: skip fragmented packets.
                    44 => {
                        let offset = u16::from_be_bytes(ip.get(at + 2..at + 4)?.try_into().ok()?);
                        if offset & 0xFFF9 != 0 {
                            return None;
                        }
                        next = *ip.get(at)?;
                        at += 8;
                    }
                    _ => return None,
                }
            }
            Some((
                IpAddr::V6(Ipv6Addr::from(src)),
                IpAddr::V6(Ipv6Addr::from(dst)),
                ip.get(at..end)?,
            ))
        }
        _ => None,
    }
}
