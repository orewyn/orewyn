//! A holder set: `"id"`, `"#tag"` or a list of IDs.

use crate::model::identifier::full_id;
use crate::wire::{Nbt, NbtCompound};

use super::PredicateData;

/// The full IDs that a holder set names.
pub(super) fn set(
    value: &Nbt,
    registry: &str,
    data: &dyn PredicateData,
) -> Result<Vec<String>, String> {
    let entry = |name: &str| {
        let name = full_id(name);
        if data.exists(registry, &name) {
            Ok(name)
        } else {
            Err(format!("Unknown {registry} '{name}'"))
        }
    };
    match value {
        Nbt::String(s) => match s.strip_prefix('#') {
            Some(tag) => {
                let tag = full_id(tag);
                data.tag(registry, &tag)
                    .ok_or_else(|| format!("Unknown {registry} tag '{tag}'"))
            }
            None => entry(s).map(|e| vec![e]),
        },
        Nbt::List(list) => list
            .items()
            .iter()
            .map(|v| entry(v.as_str().ok_or("an ID is a string")?))
            .collect(),
        _ => Err(format!("not a set of {registry}")),
    }
}

/// The set under `key`, where there is one.
pub(super) fn field(
    of: &NbtCompound,
    key: &str,
    registry: &str,
    data: &dyn PredicateData,
) -> Result<Option<Vec<String>>, String> {
    of.get(key).map(|v| set(v, registry, data)).transpose()
}

/// Whether the string value is one of the set, where there is a set.
pub(super) fn holds(set: Option<&Vec<String>>, value: Option<&Nbt>) -> bool {
    set.is_none_or(|set| {
        let value = value.and_then(Nbt::as_str).map(full_id);
        value.is_some_and(|v| set.contains(&v))
    })
}
