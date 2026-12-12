//! Decodes a Wireshark capture of the game connection into the decoded-JSON timeline that
//! upstream's battle tools read (`decoded/common/000001_BeginRoundRequest.json`, ...).

mod capture;
mod frame;
mod net;
mod output;
mod registry;
mod steps;
mod stream;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

const USAGE: &str = "usage: capture_decode <capture.pcapng|capture.pcap> [--out DIR] [--force]

Reads a Wireshark capture, finds the game connections, reassembles TCP, splits the game
packets and decodes each message with the protocol crate. Output goes to DIR (default: a
folder next to the capture named <capture>_decoded):
  decoded/common/NNNNNN_<Message>.json  one file per message in time order (upstream's layout)
  decoded/expanded/NNNNNN_<Message>.json  copies of round replies with the compressed
                                        fightStepBytes expanded into fightStep (for reading)
  decoded/undecoded/                    packets without a usable message type, as raw bodies
  index.tsv                             one line per packet
  summary.txt                           connections, counts and warnings
The login packets carry the account token; only empty markers are written for them.
--force replaces the output of an earlier run in DIR.";

fn main() -> anyhow::Result<()> {
    let mut input = None;
    let mut out = None;
    let mut force = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--out" => {
                out = Some(PathBuf::from(args.next().context("--out needs a directory")?));
            }
            "--force" => force = true,
            _ if input.is_none() && !arg.starts_with("--") => input = Some(PathBuf::from(arg)),
            _ => bail!("unexpected argument {arg}\n\n{USAGE}"),
        }
    }
    let input = input.context(USAGE)?;
    let out = out.unwrap_or_else(|| default_output(&input));
    print!("{}", run(&input, &out, force)?);
    Ok(())
}

fn default_output(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .map_or_else(|| "capture".to_owned(), |stem| stem.to_string_lossy().into_owned());
    input.with_file_name(format!("{stem}_decoded"))
}

/// Decodes `input` into `out` and returns the summary text.
pub fn run(input: &Path, out: &Path, force: bool) -> anyhow::Result<String> {
    let bytes = std::fs::read(input).with_context(|| format!("cannot read {}", input.display()))?;
    let packets = capture::read(&bytes)?;
    let segments: Vec<net::Segment> = packets.iter().filter_map(net::parse).collect();
    let job = output::Job {
        input,
        out,
        force,
        packets: packets.len(),
        segments: segments.len(),
    };
    drop(packets);
    let connections = stream::assemble(segments);
    let extraction = frame::extract(&connections);
    output::write(&job, &connections, &extraction)
}
