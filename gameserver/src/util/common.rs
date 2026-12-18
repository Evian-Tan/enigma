use crate::{error::AppError, net::packet::ServerPacket};

use sonettobuf::CmdId;
use tokio::io::{AsyncWrite, AsyncWriteExt};

pub async fn send_raw_server_message<W: AsyncWrite + Unpin + Send>(
    socket: &mut W,
    cmd_id: CmdId,
    payload: Vec<u8>,
    result_code: i16,
    up_tag: u8,
    down_tag: u8,
) -> Result<(), AppError> {
    send_server_frame(socket, cmd_id as i16, payload, result_code, up_tag, down_tag).await
}

/// Writes one server frame for a raw command id, including ids missing from `CmdId`.
pub async fn send_server_frame<W: AsyncWrite + Unpin + Send>(
    socket: &mut W,
    cmd_id: i16,
    payload: Vec<u8>,
    result_code: i16,
    up_tag: u8,
    down_tag: u8,
) -> Result<(), AppError> {
    let packet = ServerPacket {
        cmd_id,
        result_code: result_code as u16,
        up_tag,
        down_tag,
        data: payload,
    };

    socket.write_all(&packet.encode()).await?;
    Ok(())
}

pub fn encode_message<T: prost::Message>(msg: &T) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    msg.encode(&mut buf)
        .map_err(|e| AppError::Custom(e.to_string()))?;
    Ok(buf)
}
