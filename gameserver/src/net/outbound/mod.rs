use sonettobuf::CmdId;

#[derive(Clone)]
pub enum CommandPacket {
    Reply {
        cmd_id: CmdId,
        body: Vec<u8>,
        result_code: i16,
        up_tag: u8,
        down_tag: u8,
    },
    Push {
        cmd_id: CmdId,
        body: Vec<u8>,
        down_tag: u8,
    },
    /// A reply to a command id this build's protocol does not list (sent by a
    /// newer client), so it carries the raw id rather than a `CmdId`.
    RawReply {
        cmd_id: i16,
        body: Vec<u8>,
        result_code: i16,
        up_tag: u8,
        down_tag: u8,
    },
}
