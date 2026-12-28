//! The registries whose tags `host:registry` answers about.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::RegistrySync;
use crate::vanilla::worldgen::features::Tags;

/// The registries whose tags a plugin reads: the name it asks by and the folder of the tags.
pub(super) const TAGGED: [(&str, &str); 6] = [
    ("block", "block"),
    ("item", "item"),
    ("fluid", "fluid"),
    ("biome", "worldgen/biome"),
    ("enchantment", "enchantment"),
    ("entity_type", "entity_type"),
];

/// The entries of every registry that [`TAGGED`] names, by the folder of its tags.
pub(super) fn entries(registries: &RegistrySync) -> BTreeMap<&'static str, BTreeSet<String>> {
    let all = || registries.builtin.iter().chain(&registries.registries);
    TAGGED
        .iter()
        .map(|&(_, folder)| {
            let listed = all().filter(|(name, _)| name.strip_prefix("minecraft:") == Some(folder));
            let names = listed.flat_map(|(_, names)| names.iter().cloned());
            (folder, names.collect())
        })
        .collect()
}

/// The folder and tags of a registry that a plugin asks by name, if it has the tag.
pub(super) fn tags_of<'a>(
    read: &'a BTreeMap<&'static str, Tags>,
    registry: &str,
    tag: &str,
) -> Result<(&'static str, &'a Tags), String> {
    let asked = TAGGED.iter().find(|(name, _)| *name == registry);
    let Some((folder, tags)) = asked.and_then(|&(_, f)| Some((f, read.get(f)?))) else {
        let names = TAGGED.map(|(name, _)| name).join("`, `");
        return Err(format!("no tags of `{registry}`: ask for one of `{names}`"));
    };
    let short = tag.strip_prefix("minecraft:").unwrap_or(tag);
    if tags.all().any(|(name, _)| name == short) {
        Ok((folder, tags))
    } else {
        Err(format!("no {registry} tag `{tag}`"))
    }
}
