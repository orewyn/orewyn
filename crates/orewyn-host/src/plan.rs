//! Decides which plugins start: toggles, approvals, roles, the graph.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::config::{InstanceMode, PluginSettings};
use crate::plugin::contracts::generated::CONTRACTS;
use crate::plugin::{
    Approvals, ContractCatalog, Manifest, PluginId, Resolved, Role, Toggles, block_conflicts,
    event_conflicts, field_conflicts, missing_approvals, resolve, weather_conflicts,
};

use crate::plugin::host::error::BootError;
use crate::plugin::host::required::UNAPPROVED;

/// The contracts of the host, and the contracts that the plugins define in
/// their own WIT: those have one provider.
pub(crate) struct Catalog(BTreeSet<String>);

impl ContractCatalog for Catalog {
    fn exclusive(&self, contract: &str) -> Option<bool> {
        CONTRACTS
            .iter()
            .find(|c| c.id == contract)
            .map(|c| c.exclusive)
            .or_else(|| self.0.contains(contract).then_some(true))
    }
}

/// Why a plugin does not load here: the instances that it does run in.
fn wrong_role(roles: &[Role]) -> String {
    let names: Vec<&str> = roles.iter().map(|r| r.as_str()).collect();
    format!("it runs only in {} instances", names.join(" and "))
}

/// The plugins that are off before the graph is resolved, with the reason.
///
/// # Errors
///
/// A key of the config that is not a plugin ID.
pub fn initial_off(
    manifests: &[Arc<Manifest>],
    settings: &PluginSettings,
) -> Result<BTreeMap<PluginId, String>, BootError> {
    if settings.approve_all {
        tracing::warn!(
            "plugins.approve-all-permissions is on: every plugin gets the permissions it asks for; \
             set it to false in the config to approve them one by one"
        );
    }
    let off = off_by_config(manifests, settings)?;
    for m in manifests {
        if off
            .get(&m.id)
            .is_some_and(|why| why.starts_with(UNAPPROVED))
        {
            tracing::warn!(
                plugin.id = %m.id,
                "a plugin asks for permissions that the config does not approve; it stays \
                 off, and the lines that approve it are on standard error"
            );
            print_approval(m, settings);
        }
    }
    Ok(off)
}

/// As [`initial_off`], without a word about it.
pub(crate) fn off_by_config(
    manifests: &[Arc<Manifest>],
    settings: &PluginSettings,
) -> Result<BTreeMap<PluginId, String>, BootError> {
    let toggles = Toggles::new(settings.toggles.iter().map(|(k, v)| (k.as_str(), *v)))
        .map_err(BootError::Config)?;
    let role = match settings.mode {
        InstanceMode::Proxy => Role::Proxy,
        InstanceMode::Service => Role::Service,
        InstanceMode::Standalone | InstanceMode::Game => Role::Game,
    };
    let mut off = BTreeMap::new();
    for m in manifests {
        if !toggles.enabled(&m.id) {
            off.insert(m.id.clone(), "turned off in the config".to_owned());
        } else if !m.roles.contains(&role) {
            off.insert(m.id.clone(), wrong_role(&m.roles));
        } else {
            let missing = unapproved(m, settings)?;
            if !missing.is_empty() {
                let list = missing.join(", ");
                off.insert(m.id.clone(), format!("{UNAPPROVED}: {list}"));
            }
        }
    }
    Ok(off)
}

/// Prints the config lines that approve `m`. Not a log line: the log escapes
/// quotes and line breaks, and the admin copies these as they are.
#[allow(clippy::print_stderr, reason = "the admin copies these lines")]
fn print_approval(m: &Manifest, settings: &PluginSettings) {
    eprintln!("{}", approval_lines(m, settings));
}

/// The table that approves everything that `m` asks for. A permission is text of
/// the plugin's author: `{:?}` keeps its control characters off the terminal.
fn approval_lines(m: &Manifest, settings: &PluginSettings) -> String {
    let id = m.id.to_string();
    let asked = &m.permissions;
    let list: Vec<String> = asked
        .request
        .iter()
        .chain(&asked.cluster_services)
        .map(|p| format!("{p:?}"))
        .collect();
    // A toggle line and a table of one ID do not fit in one file.
    let toggle = settings.toggles.contains_key(&id) && !settings.approved.contains_key(&id);
    let (first, enabled) = if toggle {
        (
            format!("in place of the line `{id:?} = true` of [plugins]"),
            "enabled = true\n",
        )
    } else {
        (
            "if the table is there, set `approved` in its permissions".to_owned(),
            "",
        )
    };
    format!(
        "# Add to orewyn.toml to approve {id}; {first}.\n\
         [plugins.{id:?}]\n{enabled}permissions.approved = [{}]",
        list.join(", ")
    )
}

/// What `m` asks for and the config does not approve.
///
/// # Errors
///
/// A key of the config that is not a plugin ID.
pub(crate) fn unapproved(
    m: &Manifest,
    settings: &PluginSettings,
) -> Result<Vec<String>, BootError> {
    if settings.approve_all {
        return Ok(Vec::new());
    }
    let mut approvals = Approvals::default();
    for (key, set) in &settings.approved {
        let id: PluginId = key.parse().map_err(BootError::Config)?;
        approvals
            .0
            .insert(id, set.iter().cloned().collect::<BTreeSet<_>>());
    }
    Ok(missing_approvals(m, &approvals))
}

/// Resolves the graph and checks for conflicts among the plugins that start.
///
/// # Errors
///
/// The first problem of the graph, a component conflict, or bad band and rank settings.
/// The report holds the event conflicts; the caller decides what to do with it.
pub fn plan(
    manifests: &[Arc<Manifest>],
    off: &BTreeMap<PluginId, String>,
    settings: &PluginSettings,
    events: &crate::config::EventSettings,
) -> Result<(Resolved, crate::plugin::Report), BootError> {
    let graph = resolve(manifests, off, &defined(manifests))?;
    let on: Vec<&Manifest> = manifests
        .iter()
        .filter(|m| graph.enabled.contains(&m.id))
        .map(|m| &**m)
        .collect();
    field_conflicts(&on)?;
    event_conflicts(manifests)?;
    block_conflicts(&on)?;
    weather_conflicts(&on)?;
    let report = crate::plugin::host::events::report(manifests, &graph, settings, events)?;
    Ok((graph, report))
}

/// The catalogue with the contracts that the manifests provide or list as optional
/// and the host does not know. An optional contract that nobody provides is not an
/// error: the calls fail and the consumer falls back.
pub(crate) fn defined(manifests: &[Arc<Manifest>]) -> Catalog {
    Catalog(
        manifests
            .iter()
            .flat_map(|m| m.provides.keys().chain(m.optional.keys()).cloned())
            .filter(|c| !CONTRACTS.iter().any(|k| k.id == c))
            .collect(),
    )
}
