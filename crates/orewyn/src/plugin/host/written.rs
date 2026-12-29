//! A loot table, predicate, item modifier, number provider or dialog that a plugin writes out where it
//! can also name one, as vanilla's arguments take an ID or the value itself
//! ([ADR-2859](../../../docs/adr/ADR-2859-plugins-write-out-loot-data-and-dialogs.md),
//! [ADR-3167](../../../docs/adr/ADR-3167-plugins-write-out-predicates.md)).

use std::borrow::Cow;

use orewyn_model::wire::nbt::{Nbt, snbt};
use orewyn_storage::json::to_json;
use serde_json::Value;

/// The most bytes of a value that is written out.
const MAX_WRITTEN: usize = 64 * 1024;

/// What goes before the value to make it a compound.
const BEFORE: &str = "{v:";

/// Whether `text` writes a value out. No ID starts like one.
pub(super) fn is_written(text: &str) -> bool {
    text.trim_start().starts_with(['{', '['])
}

/// `text` as it is if it is a name, else the JSON of the value that it writes out as JSON or
/// SNBT. `what` names the value in a refusal.
///
/// JSON is taken as it is, so that its booleans stay booleans.
pub(super) fn written<'a>(what: &str, text: &'a str) -> Result<Cow<'a, str>, String> {
    if !is_written(text) {
        return Ok(Cow::Borrowed(text));
    }
    if text.len() > MAX_WRITTEN {
        return Err(format!("{what} is over {MAX_WRITTEN} bytes"));
    }
    if serde_json::from_str::<Value>(text).is_ok() {
        return Ok(Cow::Borrowed(text));
    }
    // The reader takes a compound, so the value goes in as its only one.
    let held = snbt::parse(&format!("{BEFORE}{text}}}")).map_err(|e| {
        let e = match e {
            snbt::ParseError::Syntax(at) => {
                snbt::ParseError::Syntax(at.saturating_sub(BEFORE.len()))
            }
            snbt::ParseError::TooDeep => e,
        };
        format!("{what} is not SNBT: {e}")
    })?;
    let value = held.get("v").filter(|_| held.len() == 1);
    let value = value.ok_or_else(|| format!("{what} is not one SNBT value"))?;
    Ok(Cow::Owned(json(value).to_string()))
}

/// The JSON of `nbt`, with the items of a list of mixed types taken out of the compounds
/// that hold them.
fn json(nbt: &Nbt) -> Value {
    match nbt {
        Nbt::List(list) => list
            .items()
            .iter()
            .map(|item| json(unwrapped(item)))
            .collect(),
        Nbt::Compound(c) => {
            let entries = c.iter().map(|(k, v)| (k.to_owned(), json(v)));
            Value::Object(entries.collect())
        }
        other => to_json(other),
    }
}

fn unwrapped(item: &Nbt) -> &Nbt {
    match item {
        Nbt::Compound(c) if c.len() == 1 => c.get("").unwrap_or(item),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::written;

    #[test]
    fn a_name_stays_and_snbt_becomes_json() {
        let written = |what, text| written(what, text).map(Cow::into_owned);
        assert_eq!(written("the table", "acme:loot"), Ok("acme:loot".into()));
        assert_eq!(
            written("the list", r#"[1b,"two",{three:3}]"#),
            Ok(r#"[1,"two",{"three":3}]"#.into())
        );
        assert_eq!(
            written("the table", "{pools:}"),
            Err("the table is not SNBT: Invalid NBT at position 7".into())
        );
    }
}
