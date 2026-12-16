#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipRecord {
    pub id: i64,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipItem {
    pub id: i64,
    pub text: String,
    pub group_id: i64,
    pub timestamp: i64,
    pub clip_order: i64,
    pub sticky: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScriptValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Missing,
}
