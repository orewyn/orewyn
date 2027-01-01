//! `show-named`: a dialog by its ID, of a data pack or of the dialog registry, or one that
//! is written out.

use crate::kernel::Worlds;
use crate::model::{DIALOG_LINK, PlayerCommand};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::written::{is_written, written};
use orewyn_datapack::Showing;
use orewyn_model::wire::nbt::snbt;
use orewyn_registry::check_dialog;
use orewyn_storage::json::{from_json, to_nbt_bytes};
use serde_json::Value;

use super::reader::failed;

/// What shows the dialog that `name` names or writes out.
pub(super) fn command(worlds: &Worlds, name: &str) -> Result<PlayerCommand, ContractError> {
    let dialogs = worlds
        .dialogs()
        .ok_or_else(|| failed("this instance has no dialogs"))?;
    let number = |name: &str| dialogs.registry.iter().position(|d| d == name);
    let showing = Showing {
        link: DIALOG_LINK,
        known: &|name| number(name).is_some(),
        tag: &|tag| {
            let members = dialogs.tags.get(tag)?.members().iter();
            Some(members.map(ToString::to_string).collect())
        },
    };
    if is_written(name) {
        let json = written("the dialog", name).map_err(failed)?;
        let dialog = serde_json::from_str(&json).map_err(|e| failed(e.to_string()))?;
        check_dialog(&dialog, &|item| shown_item(worlds, item))
            .map_err(|e| failed(format!("the dialog: {e}")))?;
        return inline(dialogs.packs.written_dialog(dialog, &showing));
    }
    let name = if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    };
    if let Some(found) = dialogs.packs.dialog(&name, &showing) {
        return inline(found);
    }
    number(&name)
        .and_then(|at| i32::try_from(at).ok())
        .map(PlayerCommand::ShowRegistryDialog)
        .ok_or_else(|| failed(format!("there is no dialog `{name}`")))
}

/// What shows these dialogs, the first at once.
fn inline(found: Result<Vec<(String, Value)>, String>) -> Result<PlayerCommand, ContractError> {
    let encoded = found.map_err(failed)?.into_iter().map(|(name, dialog)| {
        let bytes =
            to_nbt_bytes(&dialog).ok_or_else(|| failed(format!("the dialog `{name}` is empty")))?;
        Ok((name, bytes))
    });
    encoded
        .collect::<Result<_, _>>()
        .map(PlayerCommand::ShowInlineDialog)
}

/// Checks an item of a written dialog as an item argument of a command is read, so that
/// the client is not sent one that it cannot read.
fn shown_item(worlds: &Worlds, item: &Value) -> Result<(), String> {
    let id = item.get("id").and_then(Value::as_str);
    let id = id.ok_or("an item has no `id`")?;
    if let Some(key) = item.as_object().and_then(|map| {
        let known = |k: &&String| !matches!(k.as_str(), "id" | "count" | "components");
        map.keys().find(known)
    }) {
        return Err(format!("an item has no key `{key}`"));
    }
    let count = item.get("count").map(Value::as_i64);
    if count.is_some_and(|c| !c.is_some_and(|c| (1..=99).contains(&c))) {
        return Err("an item has a `count` from 1 to 99".into());
    }
    let components = item.get("components").map(|c| {
        let map = c.as_object().ok_or("`components` is not an object")?;
        let written = map.iter().map(|(name, value)| {
            if name.starts_with('!') {
                return Ok(name.clone());
            }
            let value = from_json(value).ok_or_else(|| format!("`{name}` has no value"))?;
            Ok(format!("{name}={}", snbt::write(&value)))
        });
        written.collect::<Result<Vec<_>, String>>()
    });
    let components = components.transpose()?.unwrap_or_default();
    let written = if components.is_empty() {
        id.to_owned()
    } else {
        format!("{id}[{}]", components.join(","))
    };
    let facts = worlds.facts().ok_or("this instance cannot check items")?;
    facts.written_item(&written).map(drop)
}
