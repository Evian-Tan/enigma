//! Expands the compressed fight steps of 3.9 round replies (`fightStepBytes`) into readable
//! `fightStep` lists, the same way upstream's battle_preview/src/compression.rs does: gzip,
//! then a u32 step count and, per step, a u32 length and a FightStep message (big-endian).

use std::io::Read as _;

use serde_json::{Map, Value};
use sonettobuf::{FightStep, prost::Message};

/// A copy of `value` with every `fightStepBytes` expanded, or None when it has none.
pub fn expanded(value: &Value) -> Option<Result<Value, String>> {
    if !contains_step_bytes(value) {
        return None;
    }
    let mut copy = value.clone();
    Some(expand(&mut copy).map(|()| copy))
}

fn contains_step_bytes(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.get("fightStepBytes").is_some_and(|bytes| !bytes.is_null())
                || map.values().any(contains_step_bytes)
        }
        Value::Array(values) => values.iter().any(contains_step_bytes),
        _ => false,
    }
}

fn expand(value: &mut Value) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            expand_round(map)?;
            map.values_mut().try_for_each(expand)
        }
        Value::Array(values) => values.iter_mut().try_for_each(expand),
        _ => Ok(()),
    }
}

fn expand_round(map: &mut Map<String, Value>) -> Result<(), String> {
    let Some(encoded) = map.get("fightStepBytes").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let compressed: Vec<u8> = serde_json::from_value(encoded.clone())
        .map_err(|error| format!("fightStepBytes is not a byte list: {error}"))?;
    let steps = if compressed.is_empty() {
        Vec::new()
    } else {
        let mut framed = Vec::new();
        flate2::read::MultiGzDecoder::new(compressed.as_slice())
            .read_to_end(&mut framed)
            .map_err(|error| format!("fightStepBytes is not gzip: {error}"))?;
        decode_steps(&framed)?
    };
    map.insert(
        "fightStep".to_owned(),
        serde_json::to_value(steps).map_err(|error| error.to_string())?,
    );
    map.remove("fightStepBytes");
    Ok(())
}

fn decode_steps(framed: &[u8]) -> Result<Vec<FightStep>, String> {
    let read_u32 = |at: usize| -> Result<u32, String> {
        framed
            .get(at..at + 4)
            .map(|raw| u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
            .ok_or_else(|| format!("fightStepBytes ends at byte {at}"))
    };
    let count = read_u32(0)? as usize;
    let mut steps = Vec::with_capacity(count.min(framed.len() / 4));
    let mut at = 4;
    for index in 0..count {
        let len = read_u32(at)? as usize;
        let body = framed
            .get(at + 4..at + 4 + len)
            .ok_or_else(|| format!("fightStepBytes step {index} runs past the end"))?;
        steps.push(
            FightStep::decode(body)
                .map_err(|error| format!("fightStepBytes step {index}: {error}"))?,
        );
        at += 4 + len;
    }
    if at != framed.len() {
        return Err("fightStepBytes has trailing data".to_owned());
    }
    Ok(steps)
}

#[cfg(test)]
pub(crate) fn compress_steps(steps: &[FightStep]) -> Vec<u8> {
    use std::io::Write as _;
    let mut framed = (steps.len() as u32).to_be_bytes().to_vec();
    for step in steps {
        let body = step.encode_to_vec();
        framed.extend((body.len() as u32).to_be_bytes());
        framed.extend(body);
    }
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&framed).unwrap();
    encoder.finish().unwrap()
}
