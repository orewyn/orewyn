//! What each plugin of a reload set needs, and what the replay records of it.

use std::collections::BTreeMap;

use crate::kernel::replay::{ReloadFile, ReloadRecord};
use crate::plugin::{Manifest, PluginId, Scope};

use super::Live;
use super::checks::Candidate;
use crate::plugin::host::discover::Package;

pub(super) fn package_of<'a>(c: &'a Candidate, id: &PluginId) -> Option<&'a Package> {
    c.inputs
        .packages
        .iter()
        .find(|p| p.manifests.iter().any(|m| &m.id == id))
}

pub(super) fn manifest_of<'a>(c: &'a Candidate, id: &PluginId) -> Option<&'a Manifest> {
    c.manifests.iter().find(|m| &m.id == id)
}

/// The files and the config text that differ from the plugins that run.
pub(super) fn record_of(live: &Live, c: &Candidate) -> ReloadRecord {
    let mut files: Vec<ReloadFile> = c
        .inputs
        .packages
        .iter()
        .filter(|p| live.files.get(&p.file).map(hash_of) != Some(hash_of(p)))
        .map(|p| ReloadFile {
            name: p.file.clone(),
            bytes: Some(p.bytes.clone()),
        })
        .collect();
    for name in live.files.keys() {
        if !c.inputs.packages.iter().any(|p| &p.file == name) {
            files.push(ReloadFile {
                name: name.clone(),
                bytes: None,
            });
        }
    }
    let config = (c.inputs.config_text != live.config_text)
        .then(|| c.inputs.config_text.clone())
        .flatten();
    ReloadRecord { files, config }
}

pub(super) fn hash_of(p: &Package) -> u64 {
    crate::model::hash_bytes(&p.bytes)
}

/// What each plugin of the set needs.
pub(super) enum Kind {
    Replace,
    /// The scope or the worlds change: new copies, with the state routed.
    Rescope,
    Add,
    Remove,
}

pub(super) fn kinds(live: &Live, c: &Candidate) -> BTreeMap<PluginId, Kind> {
    let mut out = BTreeMap::new();
    let mut ids: Vec<&PluginId> = live
        .graph
        .enabled
        .iter()
        .chain(c.graph.enabled.iter())
        .collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        if live.natives.contains(id) {
            continue;
        }
        let (was, now) = (
            live.graph.enabled.contains(id),
            c.graph.enabled.contains(id),
        );
        let kind = match (was, now) {
            (true, false) => Kind::Remove,
            (false, true) => Kind::Add,
            (true, true) => {
                let new_hash = package_of(c, id).map(hash_of);
                let code = new_hash != live.hashes.get(id).copied();
                let manifest = manifest_of(c, id) != live.manifests.iter().find(|m| &m.id == id);
                if placed(live, c, id) != placed_then(live, id) {
                    Kind::Rescope
                } else if code || manifest || raised_changed(live, c, id) {
                    Kind::Replace
                } else {
                    continue;
                }
            }
            (false, false) => continue,
        };
        out.insert(id.clone(), kind);
    }
    out
}

/// Whether the config started or stopped allowing the plugin's own limits.
fn raised_changed(live: &Live, c: &Candidate, id: &PluginId) -> bool {
    let id = id.to_string();
    live.settings.raised.contains(&id) != c.inputs.settings.raised.contains(&id)
}

fn placed(live: &Live, c: &Candidate, id: &PluginId) -> Option<(Scope, String)> {
    let _ = live;
    c.placements
        .get(id)
        .map(|p| (p.scope, format!("{:?}", p.select)))
}

fn placed_then(live: &Live, id: &PluginId) -> Option<(Scope, String)> {
    live.placements
        .get(id)
        .map(|p| (p.scope, format!("{:?}", p.select)))
}
