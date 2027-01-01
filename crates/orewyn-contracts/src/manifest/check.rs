//! Checks that need more than one field of a manifest.

mod cluster;
mod names;
mod queries;

use crate::plugin::error::ManifestError;
use crate::plugin::events::{CANCEL, EventDef, MergeRule, host_events};
use crate::plugin::files::{FILE_PATH_RULE, valid_file_path};
use crate::plugin::manifest::EventSub;
use crate::plugin::manifest::{
    DatabaseRequest, MAX_HARD_DEADLINE_MS, MAX_MEMORY_MIB, Manifest, is_identifier,
};

/// The largest row of a component, in bytes.
const MAX_COMPONENT_SIZE: u32 = 1024;

pub(super) use names::visible as visible_names;

pub(super) fn run(m: &Manifest) -> Result<(), ManifestError> {
    let plugin = m.id.to_string();
    let invalid = |reason: String| ManifestError::Invalid {
        plugin: plugin.clone(),
        reason,
    };
    if m.database != DatabaseRequest::default()
        && !m.permissions.request.contains("host:database/use")
    {
        let needs = "[database] needs the permission `host:database/use`";
        return Err(invalid(needs.to_owned()));
    }
    if !m.spawns.is_empty() && !m.permissions.request.contains("host:entities/write") {
        let needs = "[spawns] needs the permission `host:entities/write`";
        return Err(invalid(needs.to_owned()));
    }
    if m.permissions.network {
        return Err(ManifestError::Unsupported {
            plugin,
            reason: "permissions.network is not available: plugins open no sockets".to_owned(),
        });
    }
    cluster::services(m, &invalid)?;
    super::blocks::check(m).map_err(&invalid)?;
    super::items::check(m).map_err(&invalid)?;
    for contract in m.requires.keys() {
        if m.optional.contains_key(contract) {
            return Err(invalid(format!("{contract} is both required and optional")));
        }
    }
    if let Some(path) = m.files.keys().find(|p| !valid_file_path(p)) {
        return Err(invalid(format!(
            "[files] `{path}` is not a file path: {FILE_PATH_RULE}"
        )));
    }
    limits(m, &invalid)?;
    components(m, &invalid)?;
    queries::check(m, &invalid)?;
    events(m, &invalid)
}

fn limits(m: &Manifest, invalid: &dyn Fn(String) -> ManifestError) -> Result<(), ManifestError> {
    let deadline = m.limits.hard_deadline_ms;
    if deadline.is_some_and(|ms| !(1..=MAX_HARD_DEADLINE_MS).contains(&ms)) {
        return Err(invalid(format!(
            "[limits] hard-deadline-ms must be 1 to {MAX_HARD_DEADLINE_MS}"
        )));
    }
    let memory = m.limits.memory_mib;
    if memory.is_some_and(|mib| !(1..=MAX_MEMORY_MIB).contains(&mib)) {
        return Err(invalid(format!(
            "[limits] memory-mib must be 1 to {MAX_MEMORY_MIB}"
        )));
    }
    Ok(())
}

fn components(
    m: &Manifest,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    let namespace = m.id.as_str().split(':').next().unwrap_or_default();
    for (name, def) in &m.components {
        if !name.starts_with(&format!("{namespace}:")) {
            return Err(invalid(format!(
                "component {name} must start with the plugin's namespace `{namespace}:`"
            )));
        }
        if def.size == 0 || def.size > MAX_COMPONENT_SIZE {
            return Err(invalid(format!(
                "component {name} has size {}; use 1 to {MAX_COMPONENT_SIZE} bytes",
                def.size
            )));
        }
        if def.version == 0 {
            return Err(invalid(format!(
                "component {name} has version 0; versions start at 1"
            )));
        }
        if let Some(v) = def
            .migrates_from
            .iter()
            .find(|v| **v == 0 || **v >= def.version)
        {
            return Err(invalid(format!(
                "component {name} migrates from version {v}, which is not below its version {}",
                def.version
            )));
        }
        if m.dropped.contains(name) {
            return Err(invalid(format!(
                "component {name} is both defined and dropped"
            )));
        }
    }
    Ok(())
}

/// The event that asks a plugin for the permissions of a player.
const PERMISSIONS_WANTED: &str = "orewyn:world/permissions-wanted";

pub(super) fn events(
    m: &Manifest,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    let namespace = m.id.as_str().split(':').next().unwrap_or_default();
    for id in m.defines.keys() {
        if !id.starts_with(&format!("{namespace}:")) {
            return Err(invalid(format!(
                "event {id} must start with the plugin's namespace `{namespace}:`"
            )));
        }
        if host_events().iter().any(|e| &e.id == id) {
            return Err(invalid(format!("event {id} is an event of the host")));
        }
    }
    if m.sets_permissions() && !m.events.contains_key(PERMISSIONS_WANTED) {
        return Err(invalid(format!(
            "`host:permissions/write` needs a subscription to {PERMISSIONS_WANTED}: \
             a player runs no command until the plugin has set their permissions"
        )));
    }
    for (id, sub) in &m.events {
        let Some(def) = host_events()
            .iter()
            .find(|e| &e.id == id)
            .or_else(|| m.defines.get(id))
        else {
            of_another(id, sub).map_err(invalid)?;
            continue;
        };
        // The role of a plugin's own event is its plugin's.
        if !m.defines.contains_key(id) && !m.roles.iter().any(|r| def.roles.contains(r)) {
            return Err(invalid(format!(
                "event {id} is handled by other roles than this plugin's"
            )));
        }
        needs_answer(id, sub, def).map_err(invalid)?;
        items_of(id, sub).map_err(invalid)?;
        for (field, kinds) in sub.declared(def) {
            let Some(f) = def.field(&field) else {
                let known: Vec<&str> = def.fields.iter().map(|f| f.name.as_str()).collect();
                return Err(invalid(format!(
                    "{id} has no field `{field}`; fields: {}",
                    known.join(", ")
                )));
            };
            for k in kinds {
                if !f.kinds.contains(&k) {
                    let ok: Vec<&str> = f.kinds.iter().map(|k| k.as_str()).collect();
                    return Err(invalid(format!(
                        "{id} field `{field}` does not accept `{}`; it accepts: {}",
                        k.as_str(),
                        ok.join(", ")
                    )));
                }
            }
        }
    }
    Ok(())
}

/// An event that neither the host nor this plugin defines. One of another plugin is checked
/// when the plugins are planned.
fn of_another(id: &str, sub: &EventSub) -> Result<(), String> {
    items_of(id, sub)?;
    if id.starts_with("orewyn:") {
        return Err(format!("unknown event {id}"));
    }
    if sub.needs_answer() {
        return Err(format!(
            "{id}: an event of another plugin takes no `closed` and no `hold`"
        ));
    }
    Ok(())
}

/// The only event that is about one item which a subscription can choose.
const ITEM_ON_BLOCK: &str = "orewyn:player/use-item-on-block";

/// `items` names items, on the event of an item used on a block alone.
fn items_of(id: &str, sub: &EventSub) -> Result<(), String> {
    let Some(items) = &sub.items else {
        return Ok(());
    };
    if id != ITEM_ON_BLOCK {
        return Err(format!("{id}: only {ITEM_ON_BLOCK} takes `items`"));
    }
    if items.is_empty() {
        return Err(format!(
            "{id}: `items` is empty; leave it out to hear of every item"
        ));
    }
    match items.iter().find(|item| !is_identifier(item)) {
        Some(item) => Err(format!(
            "{id}: `{item}` is not an item, such as `minecraft:honeycomb`"
        )),
        None => Ok(()),
    }
}

/// `closed` and `hold` are for a plugin that decides an event that can be cancelled, and
/// `hold` for the chat event alone.
fn needs_answer(id: &str, sub: &EventSub, def: &EventDef) -> Result<(), String> {
    if !sub.needs_answer() {
        return Ok(());
    }
    if sub.hold && id != "orewyn:player/chat" {
        return Err(format!("{id}: only orewyn:player/chat takes `hold`"));
    }
    let key = if sub.closed { "closed" } else { "hold" };
    if sub.declared(def).is_empty() {
        return Err(format!("{id}: `{key}` needs a decision to wait for"));
    }
    let cancel = def.field(CANCEL);
    if cancel.is_none_or(|f| f.rule != MergeRule::Veto) {
        return Err(format!("{id}: `{key}` needs an event with `{CANCEL}`"));
    }
    Ok(())
}

/// Refuses the `[scaling]` table, which is gone.
pub(super) fn no_scaling(scaling: Option<&toml::Value>, plugin: &str) -> Result<(), ManifestError> {
    if scaling.is_none() {
        return Ok(());
    }
    Err(ManifestError::Unsupported {
        plugin: plugin.to_owned(),
        reason:
            "`[scaling] safe` is gone: the plugin now runs once, so delete the `[scaling]` table"
                .to_owned(),
    })
}
