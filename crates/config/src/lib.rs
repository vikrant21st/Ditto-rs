use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreferenceValue {
    Boolean(bool),
    Integer(i64),
    Text(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Preferences {
    pub values: BTreeMap<String, PreferenceValue>,
}
