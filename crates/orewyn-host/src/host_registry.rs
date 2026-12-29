//! The host contract `host:registry/read`: the facts of blocks, items and biomes. They do not change
//! while the instance runs, so decide may read them
//! ([ADR-0371](../../../docs/adr/ADR-0371-plugins-read-block-and-item-facts.md)).

use crate::kernel::Worlds;
use crate::model::command::snbt_value;
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    if let ("snbt", [Value::Str(text)]) = (function, args) {
        return snbt(text).map(Value::Bytes).map_err(failed);
    }
    let Some(facts) = worlds.facts() else {
        return Err(failed(
            "this instance has no facts of blocks, items and biomes",
        ));
    };
    match (function, args) {
        ("block", [Value::U32(state)]) => facts.block(*state).map(Value::Str),
        ("item", [Value::Str(name)]) => facts.item(name).map(Value::Str),
        ("written-item", [Value::Str(text)]) => {
            bounded(text).and_then(|()| facts.written_item(text).map(Value::Bytes))
        }
        ("item-matches", [Value::Str(predicate), Value::Bytes(item)]) => {
            bounded(predicate).and_then(|()| facts.item_matches(predicate, item).map(Value::Bool))
        }
        ("tag", [Value::Str(registry), Value::Str(tag)]) => {
            facts.tag(registry, tag).map(Value::Str)
        }
        ("tagged", [Value::Str(registry), Value::Str(tag), Value::Str(member)]) => {
            facts.tagged(registry, tag, member).map(Value::Bool)
        }
        ("correct-tool", [Value::Str(item), Value::U32(state)]) => {
            facts.correct_tool(item, *state).map(Value::Bool)
        }
        ("with-property", [Value::U32(state), Value::Str(property), Value::Str(value)]) => {
            facts.with_property(*state, property, value).map(Value::U32)
        }
        ("biome-id", [Value::Str(name)]) => facts.biome_id(name).map(Value::U32),
        ("biome-name", [Value::U32(id)]) => facts.biome_name(*id).map(Value::Str),
        ("biome-climate", [Value::U32(id)]) => facts.biome_climate(*id).map(Value::Str),
        _ => return Err(bad(function)),
    }
    .map_err(failed)
}

/// The most bytes of command text that one call reads.
const MAX_TEXT: usize = 32 * 1024;

fn bounded(text: &str) -> Result<(), String> {
    if text.len() > MAX_TEXT {
        return Err("the text of one call is at most 32 KiB".to_owned());
    }
    Ok(())
}

/// The value of the text, as `host:registry/read.snbt` gives it.
fn snbt(text: &str) -> Result<Vec<u8>, String> {
    bounded(text)?;
    snbt_value(text).ok_or_else(|| format!("not SNBT: {text}"))
}
