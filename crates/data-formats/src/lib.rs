#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipboardPayload {
    pub format_name: String,
    pub data: Vec<u8>,
}
