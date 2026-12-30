//! The dependency graph: who provides which contract, who needs it.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

use semver::Version;

use crate::plugin::error::GraphError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

mod cycle;

/// What the platform knows about a contract that a WIT file defines.
pub trait ContractCatalog {
    /// Whether the contract exists, and if so whether it is exclusive (one
    /// provider) rather than shared (all providers).
    fn exclusive(&self, contract: &str) -> Option<bool>;
}

/// A plugin that did not start, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disabled {
    /// The plugin.
    pub plugin: PluginId,
    /// Why, for the log.
    pub reason: String,
}

/// The graph of the plugins that start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resolved {
    /// The plugins that start, in plugin-ID order.
    pub enabled: Vec<PluginId>,
    /// The plugins that the admin or the graph turned off.
    pub disabled: Vec<Disabled>,
    /// The providers of each contract, in plugin-ID order.
    pub providers: BTreeMap<String, Vec<PluginId>>,
    /// For each plugin, the plugins that need it (they disable with it).
    pub hard_dependents: BTreeMap<PluginId, BTreeSet<PluginId>>,
}

impl Resolved {
    /// The plugin and every plugin that cannot run without it, directly or not.
    #[must_use]
    pub fn disabling(&self, id: &PluginId) -> Vec<PluginId> {
        let mut out = BTreeSet::new();
        let mut todo = vec![id.clone()];
        while let Some(next) = todo.pop() {
            if out.insert(next.clone()) {
                todo.extend(
                    self.hard_dependents
                        .get(&next)
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
        }
        out.into_iter().collect()
    }
}

/// Resolves the graph of `all` manifests. `off` holds the plugins that are
/// already off, with the reason, such as a toggle or a missing approval.
/// The result does not depend on the order of `all`.
///
/// A plugin that needs a contract whose providers are all off is turned
/// off too. A contract that nobody provides, or only at another version, is
/// an error, as is a cycle or two providers of an exclusive contract.
///
/// # Errors
///
/// The first problem, in plugin-ID order, naming the plugins and the contract.
pub fn resolve<M: Borrow<Manifest>>(
    all: &[M],
    off: &BTreeMap<PluginId, String>,
    catalog: &dyn ContractCatalog,
) -> Result<Resolved, GraphError> {
    let mut sorted: Vec<&Manifest> = all.iter().map(Borrow::borrow).collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    known_contracts(&sorted, catalog)?;
    let mut off = off.clone();
    while let Some((id, reason)) = next_cascade(&sorted, &off)? {
        off.insert(id, reason);
    }
    let active: Vec<&Manifest> = sorted
        .iter()
        .copied()
        .filter(|m| !off.contains_key(&m.id))
        .collect();
    let providers = providers_of(&active, catalog)?;
    let hard_dependents = cycle::check(&active, &providers)?;
    Ok(Resolved {
        enabled: active.iter().map(|m| m.id.clone()).collect(),
        disabled: off
            .into_iter()
            .map(|(plugin, reason)| Disabled { plugin, reason })
            .collect(),
        providers: providers
            .into_iter()
            .map(|(c, v)| (c, v.into_iter().map(|(id, _)| id).collect()))
            .collect(),
        hard_dependents,
    })
}

fn known_contracts(sorted: &[&Manifest], catalog: &dyn ContractCatalog) -> Result<(), GraphError> {
    for m in sorted {
        let names = m
            .provides
            .keys()
            .chain(m.requires.keys())
            .chain(m.optional.keys());
        for c in names {
            if catalog.exclusive(c).is_none() {
                return Err(GraphError::UnknownContract {
                    plugin: m.id.clone(),
                    contract: c.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Finds one plugin that needs a contract whose matching providers are all
/// off, or fails if no provider could ever match.
fn next_cascade(
    sorted: &[&Manifest],
    off: &BTreeMap<PluginId, String>,
) -> Result<Option<(PluginId, String)>, GraphError> {
    for m in sorted.iter().filter(|m| !off.contains_key(&m.id)) {
        for (contract, req) in &m.requires {
            let providers: Vec<(&PluginId, &Version)> = sorted
                .iter()
                .filter_map(|p| p.provides.get(contract).map(|v| (&p.id, v)))
                .collect();
            let matching: Vec<&PluginId> = providers
                .iter()
                .filter(|(_, v)| req.matches(v))
                .map(|(id, _)| *id)
                .collect();
            if matching.iter().any(|id| !off.contains_key(*id)) {
                continue;
            }
            if let Some(provider) = matching.first() {
                return Ok(Some((
                    m.id.clone(),
                    format!("requires {contract}, whose provider {provider} is off"),
                )));
            }
            return Err(if providers.is_empty() {
                GraphError::Missing {
                    plugin: m.id.clone(),
                    contract: contract.clone(),
                }
            } else {
                GraphError::VersionConflict {
                    plugin: m.id.clone(),
                    contract: contract.clone(),
                    wanted: req.to_string(),
                    found: providers
                        .iter()
                        .map(|(id, v)| format!("{id} provides {v}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                }
            });
        }
    }
    Ok(None)
}

type Providers = BTreeMap<String, Vec<(PluginId, Version)>>;

/// The providers among the active plugins, and the exclusivity check.
fn providers_of(
    active: &[&Manifest],
    catalog: &dyn ContractCatalog,
) -> Result<Providers, GraphError> {
    let mut providers: Providers = BTreeMap::new();
    for m in active {
        for (c, v) in &m.provides {
            providers
                .entry(c.clone())
                .or_default()
                .push((m.id.clone(), v.clone()));
        }
    }
    for (contract, list) in &providers {
        if let ([(first, _), (second, _), ..], Some(true)) =
            (list.as_slice(), catalog.exclusive(contract))
        {
            return Err(GraphError::TwoProviders {
                contract: contract.clone(),
                first: first.clone(),
                second: second.clone(),
            });
        }
    }
    Ok(providers)
}
