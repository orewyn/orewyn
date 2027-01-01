//! One advancement file, of a data pack.

use serde_json::Value;

/// One advancement file, kept as text: a tree of JSON values takes several
/// times the memory, and it is read again only to build a catalogue.
#[derive(Debug)]
pub(super) struct File {
    pub(super) parent: Option<String>,
    pub(super) json: Box<str>,
}

impl File {
    pub(super) fn of(value: &Value) -> Self {
        Self {
            parent: parent_of(value).map(str::to_owned),
            json: value.to_string().into_boxed_str(),
        }
    }
}

pub(super) fn parent_of(value: &Value) -> Option<&str> {
    value.get("parent").and_then(Value::as_str)
}
