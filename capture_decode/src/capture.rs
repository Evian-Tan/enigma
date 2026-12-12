//! Reads packets from pcapng and classic pcap files.

use anyhow::{Context, bail};

pub struct Packet {
    /// Capture time in nanoseconds since the Unix epoch (0 when the file gives none).
    pub ts_nanos: u64,
    pub linktype: u32,
    pub data: Vec<u8>,
}

pub fn read(bytes: &[u8]) -> anyhow::Result<Vec<Packet>> {
    let magic = bytes.get(0..4).context("the file is shorter than 4 bytes")?;
    match u32::from_le_bytes(magic.try_into()?) {
        0x0A0D_0D0A => read_pcapng(bytes),
        0xA1B2_C3D4 | 0xD4C3_B2A1 | 0xA1B2_3C4D | 0x4D3C_B2A1 => read_pcap(bytes),
        other => bail!("not a pcap or pcapng file (first bytes {other:#010x})"),
    }
}

#[derive(Clone, Copy)]
struct Order {
    little: bool,
}

impl Order {
    fn u16(self, bytes: &[u8], at: usize) -> Option<u16> {
        let raw: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(raw)
        } else {
            u16::from_be_bytes(raw)
        })
    }

    fn u32(self, bytes: &[u8], at: usize) -> Option<u32> {
        let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        })
    }
}

fn read_pcap(bytes: &[u8]) -> anyhow::Result<Vec<Packet>> {
    let (order, nanosecond) = match u32::from_le_bytes(bytes[0..4].try_into()?) {
        0xA1B2_C3D4 => (Order { little: true }, false),
        0xD4C3_B2A1 => (Order { little: false }, false),
        0xA1B2_3C4D => (Order { little: true }, true),
        _ => (Order { little: false }, true),
    };
    let linktype = order
        .u32(bytes, 20)
        .context("the pcap file header is truncated")?
        & 0xFFFF;
    let mut packets = Vec::new();
    let mut pos = 24;
    while let (Some(secs), Some(fraction), Some(captured)) = (
        order.u32(bytes, pos),
        order.u32(bytes, pos + 4),
        order.u32(bytes, pos + 8),
    ) {
        let start = pos + 16;
        let Some(data) = bytes.get(start..start + captured as usize) else {
            break; // the last record was cut off when the capture stopped
        };
        let fraction = u64::from(fraction);
        packets.push(Packet {
            ts_nanos: u64::from(secs) * 1_000_000_000
                + if nanosecond { fraction } else { fraction * 1_000 },
            linktype,
            data: data.to_vec(),
        });
        pos = start + captured as usize;
    }
    Ok(packets)
}

struct Interface {
    linktype: u32,
    resolution: u8,
}

fn read_pcapng(bytes: &[u8]) -> anyhow::Result<Vec<Packet>> {
    let mut packets = Vec::new();
    let mut interfaces: Vec<Interface> = Vec::new();
    let mut order = Order { little: true };
    let mut pos = 0;
    while pos + 12 <= bytes.len() {
        if bytes[pos..pos + 4] == [0x0A, 0x0D, 0x0D, 0x0A] {
            order = match bytes.get(pos + 8..pos + 12) {
                Some([0x4D, 0x3C, 0x2B, 0x1A]) => Order { little: true },
                Some([0x1A, 0x2B, 0x3C, 0x4D]) => Order { little: false },
                _ => bail!("bad pcapng section header at byte {pos}"),
            };
            interfaces.clear();
        }
        let kind = order.u32(bytes, pos).unwrap_or(0);
        let length = order.u32(bytes, pos + 4).unwrap_or(0) as usize;
        if length < 12 || length % 4 != 0 || pos + length > bytes.len() {
            break; // the last block was cut off when the capture stopped
        }
        let body = &bytes[pos + 8..pos + length - 4];
        match kind {
            1 => interfaces.push(Interface {
                linktype: u32::from(order.u16(body, 0).unwrap_or(0)),
                resolution: timestamp_resolution(order, body.get(8..).unwrap_or_default()),
            }),
            // Enhanced (6) and obsolete (2) packet blocks share the layout after the interface id.
            2 | 6 => {
                let interface = if kind == 6 {
                    order.u32(body, 0)
                } else {
                    order.u16(body, 0).map(u32::from)
                };
                let parts = (
                    interface,
                    order.u32(body, 4),
                    order.u32(body, 8),
                    order.u32(body, 12),
                );
                if let (Some(interface), Some(high), Some(low), Some(captured)) = parts
                    && let Some(interface) = interfaces.get(interface as usize)
                    && let Some(data) = body.get(20..20 + captured as usize)
                {
                    packets.push(Packet {
                        ts_nanos: to_nanos(
                            (u64::from(high) << 32) | u64::from(low),
                            interface.resolution,
                        ),
                        linktype: interface.linktype,
                        data: data.to_vec(),
                    });
                }
            }
            // Simple packet block: no timestamp, always interface 0.
            3 => {
                if let (Some(interface), Some(original)) = (interfaces.first(), order.u32(body, 0)) {
                    let captured = (original as usize).min(body.len().saturating_sub(4));
                    packets.push(Packet {
                        ts_nanos: 0,
                        linktype: interface.linktype,
                        data: body[4..4 + captured].to_vec(),
                    });
                }
            }
            _ => {}
        }
        pos += length;
    }
    Ok(packets)
}

/// The if_tsresol option of an interface description block; the default is microseconds.
fn timestamp_resolution(order: Order, mut options: &[u8]) -> u8 {
    while let (Some(code), Some(length)) = (order.u16(options, 0), order.u16(options, 2)) {
        let length = usize::from(length);
        if code == 0 {
            break;
        }
        if code == 9 && length >= 1 {
            return options.get(4).copied().unwrap_or(6);
        }
        let Some(rest) = options.get(4 + ((length + 3) & !3)..) else {
            break;
        };
        options = rest;
    }
    6
}

fn to_nanos(ts: u64, resolution: u8) -> u64 {
    let ts = u128::from(ts);
    let nanos = if resolution & 0x80 == 0 {
        match u32::from(resolution) {
            exponent @ 0..=9 => ts * 10u128.pow(9 - exponent),
            exponent @ 10..=38 => ts / 10u128.pow(exponent - 9),
            _ => 0,
        }
    } else {
        (ts * 1_000_000_000) >> u32::from(resolution & 0x7F).min(127)
    };
    u64::try_from(nanos).unwrap_or(u64::MAX)
}
