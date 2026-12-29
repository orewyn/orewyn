//! The entries and tags that plugins add, and the rules that only plugins have
//! ([ADR-2615](../../../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).

use std::collections::BTreeMap;

use orewyn_datapack::ExtraTag;
use orewyn_registry::{Candidate, parse_path};

use crate::plugin::PluginId;
use crate::plugin::host::Declared;

/// The first file that is wrong of each plugin that has one, and why.
pub(crate) type Problems = BTreeMap<PluginId, (String, String)>;

/// A tag file of a plugin.
struct Tag<'a> {
    plugin: PluginId,
    path: &'a str,
    file: orewyn_registry::File,
    json: &'a serde_json::Value,
}

/// What the plugins that may start declare.
#[derive(Default)]
pub(super) struct Added<'a> {
    pub(super) entries: Vec<Candidate>,
    /// The plugin and the path of each entry, by registry and ID.
    owners: BTreeMap<(String, String), (PluginId, String)>,
    tags: Vec<Tag<'a>>,
    pub(super) problems: Problems,
}

fn namespace(id: &str) -> &str {
    id.split_once(':').map_or(id, |(namespace, _)| namespace)
}

/// Why the plugin `id` may not add the file at `path`, or the file that it is.
fn file_of(id: &PluginId, plugin: &Declared, path: &str) -> Result<orewyn_registry::File, String> {
    if !plugin.may_add {
        let why = "it does not ask for the permission `host:registry/write`";
        return Err(why.into());
    }
    let file = parse_path(path).ok_or("plugins add no such file")?;
    if !file.tag && namespace(&file.id) != namespace(id.as_str()) {
        return Err("an entry is in the namespace of its plugin".into());
    }
    Ok(file)
}

impl<'a> Added<'a> {
    pub(super) fn of(plugins: &'a BTreeMap<PluginId, Declared>) -> Self {
        let mut out = Self::default();
        for (id, plugin) in plugins {
            for (path, json) in &plugin.files {
                match file_of(id, plugin, path) {
                    Err(why) => out.problem(id, path, why),
                    Ok(file) if file.tag => {
                        out.tags.push(Tag {
                            plugin: id.clone(),
                            path,
                            file,
                            json,
                        });
                    }
                    Ok(file) => {
                        let key = (file.registry.to_owned(), file.id.clone());
                        out.owners.insert(key, (id.clone(), path.clone()));
                        out.entries.push(Candidate {
                            registry: file.registry.to_owned(),
                            id: file.id,
                            json: Ok(json.clone()),
                        });
                    }
                }
            }
        }
        out
    }

    fn problem(&mut self, plugin: &PluginId, path: &str, why: String) {
        self.problems
            .entry(plugin.clone())
            .or_insert_with(|| (path.to_owned(), why));
    }

    /// The tags, for the tags of the vanilla data.
    pub(super) fn tags(&self) -> Vec<ExtraTag<'_>> {
        let tags = self.tags.iter().map(|t| ExtraTag {
            registry: t.file.registry,
            id: &t.file.id,
            json: t.json,
        });
        tags.collect()
    }

    /// The tag at `at` of [`Added::tags`] is left out.
    pub(super) fn tag_refused(&mut self, at: usize, why: String) {
        let tag = self.tags.get(at).map(|t| (t.plugin.clone(), t.path));
        if let Some((plugin, path)) = tag {
            self.problem(&plugin, path, why);
        }
    }

    /// Whether a plugin gave the entry, which it then answers for.
    pub(super) fn entry_refused(&mut self, registry: &str, id: &str, why: &str) -> bool {
        let key = (registry.to_owned(), id.to_owned());
        let Some((plugin, path)) = self.owners.get(&key).cloned() else {
            return false;
        };
        self.problem(&plugin, &path, why.to_owned());
        true
    }

    /// A pack's entry of the same ID takes the place of a plugin's.
    pub(super) fn overridden(&mut self, packs: &[Candidate]) {
        for c in packs {
            self.owners.remove(&(c.registry.clone(), c.id.clone()));
        }
    }
}
