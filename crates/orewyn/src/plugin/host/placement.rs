//! Where each plugin runs: its scope and the worlds where it is enabled.
//! A scope or a world list that is not allowed stops the start, with a
//! message that names the plugin and the reason.

use std::collections::BTreeMap;

use crate::config::{PluginSettings, Preset};
use crate::model::WorldSet;
use crate::plugin::contracts::generated::CONTRACTS;
use crate::plugin::{Manifest, PluginId, Scope, ScopeSettings, WorldSelect, check_scope, declares};

use crate::plugin::host::error::BootError;

/// The scope of one plugin and where it is enabled.
#[derive(Debug, Clone)]
pub struct Placement {
    /// The scope.
    pub scope: Scope,
    /// The worlds where it is enabled.
    pub select: WorldSelect,
}

fn refuse(why: impl Into<String>) -> BootError {
    BootError::Scope(why.into())
}

/// Decides the placement of each enabled plugin.
///
/// # Errors
///
/// The first plugin whose scope or `worlds` list is not allowed.
pub fn decide(
    manifests: &[Manifest],
    enabled: &[PluginId],
    settings: &PluginSettings,
    worlds: &WorldSet,
) -> Result<BTreeMap<PluginId, Placement>, BootError> {
    let config =
        ScopeSettings::new(&settings.scopes, &settings.worlds).map_err(BootError::Config)?;
    let mut out = BTreeMap::new();
    for m in manifests.iter().filter(|m| enabled.contains(&m.id)) {
        let scope = if config.has_scope(&m.id) {
            config
                .scope_of(&m.id)
                .map_err(|e| refuse(format!("{}: {e}", m.id)))?
        } else if settings.preset == Preset::Performance
            && m.kind.is_foundation()
            && declares(m, Scope::Region)
        {
            Scope::Region
        } else {
            Scope::Instance
        };
        check_scope(m, scope).map_err(refuse)?;
        claims_once(m, scope)?;
        if scope != Scope::Instance {
            routable(m, scope)?;
        }
        if let Some(list) = config.worlds_of(&m.id) {
            for entry in list.iter().filter(|e| !e.ends_with('*')) {
                if worlds.get(entry).is_none() {
                    return Err(refuse(format!(
                        "{}: the `worlds` entry `{entry}` matches no persistent world; use a prefix with `*` for temporary worlds",
                        m.id
                    )));
                }
            }
        } else if m.kind.is_extension() && !m.kind.is_foundation() {
            tracing::info!(
                plugin.id = %m.id,
                "the extension has no `worlds` list, so it runs in the default world only ({})",
                worlds.default
            );
        }
        out.insert(
            m.id.clone(),
            Placement {
                scope,
                select: config.selection(m, &worlds.default),
            },
        );
    }
    Ok(out)
}

/// A plugin that claims blocks runs once for the instance: one call for each world.
fn claims_once(m: &Manifest, scope: Scope) -> Result<(), BootError> {
    if scope == Scope::Instance || m.blocks.is_empty() {
        return Ok(());
    }
    Err(refuse(format!(
        "{}: a plugin that claims blocks (`[blocks]`) runs once for the instance; remove its `scope` from the config",
        m.id
    )))
}

/// A plugin can run at world or region scope only if every function of every
/// contract it provides is routable.
fn routable(m: &Manifest, scope: Scope) -> Result<(), BootError> {
    for contract in m.provides.keys() {
        let Some(info) = CONTRACTS.iter().find(|c| c.id == contract) else {
            continue;
        };
        if let Some((function, _)) = info.functions.iter().find(|(_, r)| !r) {
            return Err(refuse(format!(
                "{} is set to `scope = \"{}\"`, but `{contract}.{function}` has no world, player or other routable handle, so a call cannot find its copy",
                m.id,
                scope.as_str()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
