//! Checks that need more than one field of a manifest.

use crate::error::ManifestError;
use crate::events::{EVENTS, HOST_COMPONENTS, PLAYERS_READ};
use crate::manifest::Manifest;
use crate::permissions::WRITE_PREFIX;

/// The largest row of a component, in bytes.
const MAX_COMPONENT_SIZE: u32 = 1024;

pub(super) fn run(m: &Manifest) -> Result<(), ManifestError> {
    let plugin = m.id.to_string();
    let invalid = |reason: String| ManifestError::Invalid {
        plugin: plugin.clone(),
        reason,
    };
    scaling(m, &plugin)?;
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
    components(m, &invalid)?;
    queries(m, &invalid)?;
    events(m, &invalid)
}

fn scaling(m: &Manifest, plugin: &str) -> Result<(), ManifestError> {
    for scope in &m.scaling.safe {
        let reason = match scope.as_str() {
            "instance" => continue,
            "world" => "scaling scope `world` comes in milestone 0.0.3".to_owned(),
            "region" => "scaling scope `region` comes in milestone 0.0.6".to_owned(),
            other => format!("unknown scaling scope `{other}`; 0.0.2 runs `instance` only"),
        };
        return Err(ManifestError::Unsupported {
            plugin: plugin.to_owned(),
            reason,
        });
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
    for (id, sub) in &m.events {
        let Some(def) = EVENTS.iter().find(|e| e.id == id) else {
            return Err(invalid(format!("unknown event {id}")));
        };
        if !m.roles.iter().any(|r| def.roles.contains(r)) {
            return Err(invalid(format!(
                "event {id} is handled by other roles than this plugin's"
            )));
        }
        for field in &sub.sets {
            if !def.fields.iter().any(|f| f.name == field) {
                let known: Vec<&str> = def.fields.iter().map(|f| f.name).collect();
                return Err(invalid(format!(
                    "{id} has no field `{field}`; fields: {}",
                    known.join(", ")
                )));
            }
        }
    }
    Ok(())
}
