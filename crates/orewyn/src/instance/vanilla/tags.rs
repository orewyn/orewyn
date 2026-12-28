//! The tags and recipes of the data packs on top of vanilla's, and the tags that clients are
//! sent.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_datapack::{Content, Packs};

use crate::config::Config;
use crate::model::RegistrySync;
use crate::version::VERSION_NAME;
use orewyn_model::model::Tag;

/// The entries of each registry with their IDs, by the folder of its tags, such as `block`.
fn entries(sync: &RegistrySync) -> BTreeMap<String, BTreeMap<String, i32>> {
    let all = sync.builtin.iter().chain(&sync.registries);
    all.map(|(registry, names)| {
        let registry = registry.strip_prefix("minecraft:").unwrap_or(registry);
        let ids = names.iter().cloned().zip(0..).collect();
        (registry.to_owned(), ids)
    })
    .collect()
}

/// What an instance reads of vanilla and its data packs before anything else.
pub(crate) struct Data {
    /// The registries, with the tags that clients are sent.
    pub(crate) registries: RegistrySync,
    pub(crate) packs: Arc<Packs>,
    /// The tags and recipes of vanilla with those of the packs.
    pub(crate) content: Arc<Content>,
}

/// Reads the registries, opens the packs of the default world and merges their tags and
/// recipes.
///
/// # Errors
///
/// A file of the vanilla data cannot be read.
pub(crate) fn read(config: &Config) -> anyhow::Result<Data> {
    read_with(config, crate::instance::data_packs::of(config))
}

/// As [`read`], with the packs that a reload opened.
///
/// # Errors
///
/// As [`read`].
pub(crate) fn read_with(config: &Config, packs: Arc<Packs>) -> anyhow::Result<Data> {
    let mut registries = super::load(&config.data_dir)?;
    let content = content(&config.data_dir, &packs, &mut registries)?;
    Ok(Data {
        registries,
        packs,
        content,
    })
}

fn content(
    data_dir: &Path,
    packs: &Packs,
    sync: &mut RegistrySync,
) -> anyhow::Result<Arc<Content>> {
    let entries = entries(sync);
    // A registry that the data does not list, such as of villager trades, is not checked.
    let known = |registry: &str, id: &str| {
        let ids = entries.get(registry);
        // The dialogs of packs are no entries of the registry, but their tags name them.
        ids.is_none_or(|ids| ids.contains_key(id)) || (registry == "dialog" && packs.has_dialog(id))
    };
    let content = Content::load(&data_dir.join(VERSION_NAME), packs, &known)
        .context("reading the tags and recipes: run `cargo xtask extract-data`")?;
    if content.tags.from_packs() != 0 {
        for registry in content.tags.registries() {
            let Some(ids) = entries.get(registry) else {
                continue;
            };
            let tags = content.tags.of(registry).map(|(tag, members)| {
                let members: BTreeSet<i32> =
                    members.iter().filter_map(|m| ids.get(m).copied()).collect();
                (tag.to_owned(), members.into_iter().collect())
            });
            set(sync, format!("minecraft:{registry}"), tags.collect());
        }
    }
    Ok(Arc::new(content))
}

/// The loot tables of blocks, containers and plugins, with the tags and recipes of
/// `content`. The plugin host reads them at the start.
pub(crate) fn loot(data_dir: &Path, content: &Arc<Content>) -> Arc<crate::vanilla::loot::Book> {
    let book = crate::vanilla::loot::Book::new(data_dir.join(VERSION_NAME));
    Arc::new(book.with_content(Arc::clone(content)))
}

fn set(sync: &mut RegistrySync, registry: String, tags: Vec<Tag>) {
    match sync.tags.iter_mut().find(|(name, _)| *name == registry) {
        Some((_, old)) => *old = tags,
        None => sync.tags.push((registry, tags)),
    }
}
