//! Checks that need more than one field of a manifest.

use crate::plugin::error::ManifestError;
use crate::plugin::events::{HOST_COMPONENTS, PLAYERS_READ, host_events};
use crate::plugin::files::{FILE_PATH_RULE, valid_file_path};
use crate::plugin::manifest::{
    DatabaseRequest, ENGINE_CONTRACTS, MAX_HARD_DEADLINE_MS, MAX_MEMORY_MIB, Manifest,
};
use crate::plugin::permissions::WRITE_PREFIX;

/// The largest row of a component, in bytes.
const MAX_COMPONENT_SIZE: u32 = 1024;

pub(super) fn run(m: &Manifest) -> Result<(), ManifestError> {
    let plugin = m.id.to_string();
    let invalid = |reason: String| ManifestError::Invalid {
        plugin: plugin.clone(),
        reason,
    };
    scaling(m, &plugin)?;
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
    if !m.permissions.cluster_services.is_empty() {
        return Err(ManifestError::Unsupported {
            plugin,
            reason: "permissions.cluster-services needs cluster scope, which is not built yet"
                .to_owned(),
        });
    }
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
    kinds(m, &invalid)?;
    components(m, &invalid)?;
    queries(m, &invalid)?;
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

/// A foundation provides an engine contract, and only a foundation does.
fn kinds(m: &Manifest, invalid: &dyn Fn(String) -> ManifestError) -> Result<(), ManifestError> {
    let engine: Vec<&str> = m
        .provides
        .keys()
        .map(String::as_str)
        .filter(|c| ENGINE_CONTRACTS.contains(c))
        .collect();
    if m.kind.is_foundation() && engine.is_empty() {
        return Err(invalid(format!(
            "the kind `foundation` needs an engine contract in [provides] ({}); \
             a plugin that provides none is an `extension`",
            ENGINE_CONTRACTS.join(", ")
        )));
    }
    if !m.kind.is_foundation() && !engine.is_empty() {
        return Err(invalid(format!(
            "{} is an engine contract; a plugin that provides it needs the kind \
             `foundation` (use `kind = [\"foundation\", \"extension\"]` to add game logic)",
            engine.join(", ")
        )));
    }
    Ok(())
}

fn scaling(m: &Manifest, plugin: &str) -> Result<(), ManifestError> {
    for scope in &m.scaling.safe {
        if !matches!(scope.as_str(), "instance" | "world" | "region") {
            return Err(ManifestError::Unsupported {
                plugin: plugin.to_owned(),
                reason: format!(
                    "unknown scaling scope `{scope}`; use `instance`, `world` or `region`"
                ),
            });
        }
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

fn queries(m: &Manifest, invalid: &dyn Fn(String) -> ManifestError) -> Result<(), ManifestError> {
    for (name, q) in &m.queries {
        if q.read.is_empty() && q.write.is_empty() && q.with.is_empty() {
            return Err(invalid(format!(
                "query `{name}` reads, writes or filters nothing"
            )));
        }
        for c in q.read.iter().chain(&q.with).chain(&q.without) {
            let host = c.starts_with("host:");
            if host && !HOST_COMPONENTS.iter().any(|(h, _)| h == c) {
                return Err(invalid(format!(
                    "query `{name}`: {c} is not a host component"
                )));
            }
            if c.starts_with("host:player/") && !m.permissions.request.contains(PLAYERS_READ) {
                return Err(invalid(format!(
                    "query `{name}` reads {c}, which needs the permission {PLAYERS_READ}"
                )));
            }
        }
        if let Some(c) = q.read_versions.keys().find(|c| !q.read.contains(c)) {
            return Err(invalid(format!(
                "query `{name}` gives a version for {c}, which it does not read"
            )));
        }
        for c in &q.write {
            if c.starts_with("host:") {
                return Err(invalid(format!(
                    "query `{name}` writes {c}; the host owns host components"
                )));
            }
            let grant = format!("{WRITE_PREFIX}{c}");
            if !m.components.contains_key(c) && !m.permissions.request.contains(&grant) {
                return Err(invalid(format!(
                    "query `{name}` writes {c}, which the plugin does not define; \
                     ask for the permission {grant} and have the admin approve it"
                )));
            }
        }
    }
    Ok(())
}

fn events(m: &Manifest, invalid: &dyn Fn(String) -> ManifestError) -> Result<(), ManifestError> {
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
    for (id, sub) in &m.events {
        let Some(def) = host_events()
            .iter()
            .find(|e| &e.id == id)
            .or_else(|| m.defines.get(id))
        else {
            // An event of another plugin is checked when the plugins are planned.
            if id.starts_with("orewyn:") {
                return Err(invalid(format!("unknown event {id}")));
            }
            continue;
        };
        if !m.roles.iter().any(|r| def.roles.contains(r)) {
            return Err(invalid(format!(
                "event {id} is handled by other roles than this plugin's"
            )));
        }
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
