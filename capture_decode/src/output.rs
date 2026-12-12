//! Writes the decoded timeline, the packet index and the summary.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    io::Read as _,
    path::Path,
};

use anyhow::{Context as _, bail};

use crate::{
    frame::{Extraction, Frame, Side},
    registry,
    stream::Connection,
};

pub struct Job<'a> {
    pub input: &'a Path,
    pub out: &'a Path,
    pub force: bool,
    pub packets: usize,
    pub segments: usize,
}

#[derive(Default)]
struct Counts {
    decoded: usize,
    decompressed: usize,
    login: usize,
    /// Empty packets for commands whose protocol has no message type (nothing to decode).
    empty: usize,
    no_message_type: usize,
    unknown_command: usize,
    failed: usize,
    length_differs: usize,
    expanded: usize,
    expand_failed: usize,
}

pub fn write(job: &Job, connections: &[Connection], extraction: &Extraction) -> anyhow::Result<String> {
    prepare(job.out, job.force)?;
    let common = job.out.join("decoded").join("common");
    let undecoded = job.out.join("decoded").join("undecoded");
    let expanded = job.out.join("decoded").join("expanded");
    fs::create_dir_all(&common).with_context(|| format!("cannot create {}", common.display()))?;
    fs::create_dir_all(&undecoded)?;
    fs::create_dir_all(&expanded)?;

    let first_ts = extraction.frames.first().map_or(0, |f| f.ts_nanos);
    let mut index = String::from(
        "seq\trel_s\tepoch_ms\tconn\tdir\tcmd_id\tcommand\tmessage\tresult\tclient_seq\tup_tag\tdown_tag\tbytes\treencoded\tstatus\n",
    );
    let mut counts = Counts::default();
    let mut per_command: BTreeMap<String, usize> = BTreeMap::new();
    for (i, frame) in extraction.frames.iter().enumerate() {
        let seq = i + 1;
        let command = registry::command_name(frame.cmd_id);
        let message = command.and_then(|command| message_for(command, frame.side));
        let dirs = Dirs {
            common: &common,
            undecoded: &undecoded,
            expanded: &expanded,
        };
        let (status, reencoded) = emit(seq, frame, command, message, &dirs, &mut counts)?;
        *per_command
            .entry(command.map_or_else(|| format!("(unknown {})", frame.cmd_id), str::to_owned))
            .or_default() += 1;
        writeln!(
            index,
            "{seq}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{status}",
            frame.ts_nanos.saturating_sub(first_ts) as f64 / 1e9,
            frame.ts_nanos / 1_000_000,
            frame.connection,
            match frame.side {
                Side::Client => "C2S",
                Side::Server => "S2C",
            },
            frame.cmd_id,
            command.unwrap_or("?"),
            message.unwrap_or("-"),
            show(frame.result_code),
            show(frame.sequence),
            frame.up_tag,
            show(frame.down_tag),
            frame.body.len(),
            show(reencoded),
        )?;
    }
    fs::write(job.out.join("index.tsv"), index)?;
    let summary = summarize(job, connections, extraction, &counts, &per_command, &common);
    fs::write(job.out.join("summary.txt"), &summary)?;
    Ok(summary)
}

/// Removes an earlier run's output (only the files this tool writes) when --force is given.
fn prepare(out: &Path, force: bool) -> anyhow::Result<()> {
    let ours: Vec<_> = ["decoded", "index.tsv", "summary.txt"]
        .iter()
        .map(|name| out.join(name))
        .filter(|path| path.exists())
        .collect();
    if ours.is_empty() {
        return Ok(());
    }
    if !force {
        bail!(
            "{} already holds decoded output; pass --force to replace it",
            out.display()
        );
    }
    for path in ours {
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn message_for(command: &str, side: Side) -> Option<&'static str> {
    if command == registry::LOGIN {
        return Some(match side {
            Side::Client => "LoginRequest",
            Side::Server => "LoginReply",
        });
    }
    let (up, down) = registry::message_names(command);
    match side {
        Side::Client => up,
        Side::Server => down,
    }
}

struct Dirs<'a> {
    common: &'a Path,
    undecoded: &'a Path,
    expanded: &'a Path,
}

fn emit(
    seq: usize,
    frame: &Frame,
    command: Option<&str>,
    message: Option<&str>,
    dirs: &Dirs,
    counts: &mut Counts,
) -> anyhow::Result<(String, Option<usize>)> {
    let (common, undecoded) = (dirs.common, dirs.undecoded);
    let direction = match frame.side {
        Side::Client => "c2s",
        Side::Server => "s2c",
    };
    let Some(message) = message else {
        if command.is_some() && frame.body.is_empty() {
            counts.empty += 1;
            return Ok(("empty, no message type needed".to_owned(), None));
        }
        let label = command.map_or_else(|| format!("Cmd{}", frame.cmd_id), str::to_owned);
        fs::write(undecoded.join(format!("{seq:06}_{label}_{direction}.bin")), &frame.body)?;
        return Ok(if command.is_some() {
            counts.no_message_type += 1;
            ("no message type in the protocol".to_owned(), None)
        } else {
            counts.unknown_command += 1;
            ("unknown command".to_owned(), None)
        });
    };
    if command == Some(registry::LOGIN) {
        // The login packets hold the account id and token: keep only a marker, which
        // upstream's tools use to tell sessions apart.
        fs::write(common.join(format!("{seq:06}_{message}.json")), "{}\n")?;
        counts.login += 1;
        return Ok(("login marker (body not written)".to_owned(), None));
    }

    let direct = registry::decode_message(message, &frame.body)
        .context("the generated table lists every message type it maps to")?;
    let (decoded, source_len, note) = match direct {
        Ok(decoded) => (decoded, frame.body.len(), ""),
        Err(error) => {
            let retried = inflate(&frame.body).and_then(|plain| {
                let decoded = registry::decode_message(message, &plain)?.ok()?;
                Some((decoded, plain.len()))
            });
            let Some((decoded, plain_len)) = retried else {
                fs::write(undecoded.join(format!("{seq:06}_{message}_{direction}.bin")), &frame.body)?;
                counts.failed += 1;
                return Ok((format!("decode failed: {error}"), None));
            };
            counts.decompressed += 1;
            (decoded, plain_len, " (decompressed)")
        }
    };
    let mut json = decoded.json;
    strip_nulls(&mut json);
    let text = serde_json::to_string_pretty(&json)?;
    fs::write(common.join(format!("{seq:06}_{message}.json")), text + "\n")?;
    counts.decoded += 1;
    let mut status = format!("decoded{note}");
    if decoded.reencoded_len != source_len {
        counts.length_differs += 1;
        status.push_str("; re-encoded length differs");
    }
    match crate::steps::expanded(&json) {
        Some(Ok(mut value)) => {
            strip_nulls(&mut value);
            let text = serde_json::to_string_pretty(&value)?;
            fs::write(dirs.expanded.join(format!("{seq:06}_{message}.json")), text + "\n")?;
            counts.expanded += 1;
            status.push_str("; steps expanded");
        }
        Some(Err(error)) => {
            counts.expand_failed += 1;
            status.push_str(&format!("; steps not expanded: {error}"));
        }
        None => {}
    }
    Ok((status, Some(decoded.reencoded_len)))
}

/// Drops unset fields. The protocol crate serializes them as null; upstream's captures leave
/// them out, and its tools reject a null where they expect a value (`isBalance`).
fn strip_nulls(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|_, field| !field.is_null());
            map.values_mut().for_each(strip_nulls);
        }
        serde_json::Value::Array(values) => values.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

/// The body decompressed, if it looks like a gzip or zlib stream. The private server never
/// compresses; this only covers the chance that the official server does.
fn inflate(body: &[u8]) -> Option<Vec<u8>> {
    let mut plain = Vec::new();
    match body {
        [0x1F, 0x8B, ..] => {
            flate2::read::GzDecoder::new(body).read_to_end(&mut plain).ok()?;
        }
        [0x78, 0x01 | 0x5E | 0x9C | 0xDA, ..] => {
            flate2::read::ZlibDecoder::new(body).read_to_end(&mut plain).ok()?;
        }
        _ => return None,
    }
    Some(plain)
}

fn show<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn summarize(
    job: &Job,
    connections: &[Connection],
    extraction: &Extraction,
    counts: &Counts,
    per_command: &BTreeMap<String, usize>,
    common: &Path,
) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "capture:      {}", job.input.display());
    let _ = writeln!(s, "packets:      {} ({} TCP segments)", job.packets, job.segments);
    let _ = writeln!(
        s,
        "connections:  {} TCP, {} of them game connections",
        connections.len(),
        extraction.game.len()
    );

    for game in &extraction.game {
        let Some(connection) = connections.iter().find(|c| c.id == game.id) else {
            continue;
        };
        let (client, server) = if game.swapped {
            (connection.server, connection.client)
        } else {
            (connection.client, connection.server)
        };
        let _ = writeln!(s, "\ngame connection #{}: {client} -> {server}", connection.id);
        if !connection.handshake_seen {
            let _ = writeln!(s, "  the capture started after this connection was opened");
        }
        let missing = connection.upstream.missing_bytes + connection.downstream.missing_bytes;
        if missing > 0 {
            let _ = writeln!(s, "  {missing} bytes were not captured (packet loss)");
        }
        for (label, stats) in [("client -> server", &game.client), ("server -> client", &game.server)] {
            let _ = writeln!(
                s,
                "  {label}: {} packets, {} with unknown commands, {} bytes skipped in {} resyncs, {} bytes cut off at the end",
                stats.packets, stats.unknown_commands, stats.skipped_bytes, stats.resyncs, stats.truncated_tail
            );
        }
    }

    let mut others: Vec<&Connection> = connections
        .iter()
        .filter(|c| extraction.game.iter().all(|g| g.id != c.id))
        .collect();
    if !others.is_empty() {
        others.sort_by_key(|c| std::cmp::Reverse(c.upstream.bytes + c.downstream.bytes));
        let _ = writeln!(s, "\nother connections (largest first, not game traffic):");
        for c in others.iter().take(8) {
            let _ = writeln!(
                s,
                "  #{} {} -> {}  {} B up, {} B down",
                c.id, c.client, c.server, c.upstream.bytes, c.downstream.bytes
            );
        }
        if others.len() > 8 {
            let _ = writeln!(s, "  ... and {} more", others.len() - 8);
        }
    }

    let _ = writeln!(s, "\nmessages:     {}", extraction.frames.len());
    let _ = writeln!(s, "  decoded:              {}", counts.decoded);
    if counts.decompressed > 0 {
        let _ = writeln!(s, "    of them decompressed: {}", counts.decompressed);
    }
    let _ = writeln!(s, "  login markers:        {}", counts.login);
    let _ = writeln!(s, "  empty, no type needed: {}", counts.empty);
    let _ = writeln!(s, "  no message type:      {}", counts.no_message_type);
    let _ = writeln!(s, "  unknown commands:     {}", counts.unknown_command);
    let _ = writeln!(s, "  failed to decode:     {}", counts.failed);
    let _ = writeln!(s, "  re-encoded length differs: {}", counts.length_differs);
    let _ = writeln!(
        s,
        "  fight steps expanded: {} (into decoded/expanded), failed: {}",
        counts.expanded, counts.expand_failed
    );

    let mut top: Vec<(&String, &usize)> = per_command.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    if !top.is_empty() {
        let _ = writeln!(s, "\nmost frequent commands:");
        for (command, count) in top.iter().take(15) {
            let _ = writeln!(s, "  {count:>6}  {command}");
        }
    }

    let (exact, by_suffix, unmapped) = registry::MAPPING_STATS;
    let _ = writeln!(
        s,
        "\nprotocol table: {exact} commands matched by name, {by_suffix} after dropping a module prefix, {unmapped} without a message type"
    );
    let _ = writeln!(s, "output:       {}", common.display());

    let mut warnings = Vec::new();
    if extraction.game.is_empty() {
        warnings.push(
            "No game connection was found. Was the capture running while the game logged in? \
             If the traffic is encrypted, stop here and check before going further."
                .to_owned(),
        );
    }
    let game_data_missing = extraction.game.iter().any(|game| {
        connections
            .iter()
            .find(|c| c.id == game.id)
            .is_some_and(|c| c.upstream.missing_bytes + c.downstream.missing_bytes > 0)
    });
    if game_data_missing {
        warnings.push(
            "Some TCP data was not captured; messages around those gaps can be missing.".to_owned(),
        );
    }
    if counts.length_differs > 0 {
        warnings.push(format!(
            "{} messages re-encode to a different length: the official client may be newer than \
             our protocol, or a message type was guessed wrong. See index.tsv.",
            counts.length_differs
        ));
    }
    if counts.failed + counts.unknown_command + counts.no_message_type > 0 {
        warnings.push(
            "Some packets were not decoded; their raw bodies are in decoded/undecoded.".to_owned(),
        );
    }
    if !warnings.is_empty() {
        let _ = writeln!(s, "\nwarnings:");
        for warning in warnings {
            let _ = writeln!(s, "  - {warning}");
        }
    }
    s
}
