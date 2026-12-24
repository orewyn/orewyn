//! Small helpers over the worldgen JSON.

use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;

/// The string `key` of `v`.
pub(super) fn text<'a>(v: &'a Value, key: &str, what: &str) -> Result<&'a str, DataError> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid(format!("{what}: missing string `{key}`")))
}

/// The integer `key` of `v`.
pub(super) fn int(v: &Value, key: &str, what: &str) -> Result<i32, DataError> {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| DataError::invalid(format!("{what}: missing integer `{key}`")))
}

/// The array `key` of `v`.
pub(super) fn list<'a>(v: &'a Value, key: &str, what: &str) -> Result<&'a [Value], DataError> {
    v.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| DataError::invalid(format!("{what}: missing list `{key}`")))
}

/// The ID with the `minecraft:` namespace.
pub(super) fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The path of an ID, without its namespace.
pub(super) fn path(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}
