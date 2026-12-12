//! Command ids and message types, taken from the protocol crate (see build.rs).

use sonettobuf::{CmdId, prost::Message};

/// The login command carries a raw account id and token, not a protobuf message.
pub const LOGIN: &str = "LoginCmd";

/// A decoded message as JSON, plus the length it re-encodes to. A different length than the
/// packet's payload means fields the protocol crate does not know, or a wrong message type.
pub struct Decoded {
    pub json: serde_json::Value,
    pub reencoded_len: usize,
}

include!(concat!(env!("OUT_DIR"), "/registry.rs"));

fn decode_as<T: Message + Default + serde::Serialize>(data: &[u8]) -> Result<Decoded, String> {
    let message = T::decode(data).map_err(|error| error.to_string())?;
    let json = serde_json::to_value(&message).map_err(|error| error.to_string())?;
    Ok(Decoded {
        json,
        reencoded_len: message.encoded_len(),
    })
}

/// The protocol's name for a command id, such as "BeginRoundCmd".
pub fn command_name(cmd_id: i16) -> Option<&'static str> {
    CmdId::try_from(i32::from(cmd_id))
        .ok()
        .map(|command| command.as_str_name())
}
