//! The tags and recipes of the data packs on top of vanilla's, and the tags that clients are
//! sent.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_datapack::{Content, Packs};

use crate::config::Config;
use crate::instance::vanilla::added::{self, files_of, keep_numbered};
use crate::instance::vanilla::plugins::{Added, Problems};
use crate::model::RegistrySync;
use crate::plugin::PluginId;
use crate::plugin::host::{Declared, NativePlugin, Refusal, RegistryData, declared_data};
use crate::version::VERSION_NAME;
use orewyn_model::model::Tag;
use orewyn_registry::Candidate;
use orewyn_shared::world::BlockRegistry;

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
    /// The block report.
    pub(crate) blocks: BlockRegistry,
    /// The registries, with the tags that clients are sent.
    pub(crate) registries: RegistrySync,
    pub(crate) packs: Arc<Packs>,
    /// The tags and recipes of vanilla with those of the packs.
    pub(crate) content: Arc<Content>,
}

/// Reads the block report and the registries, opens the packs of the default world and merges their tags,
/// entries and recipes with those of the plugins. A plugin with a file that is wrong is
/// refused, and what is left is read again.
///
/// # Errors
///
/// A file of the vanilla data cannot be read, or the plugins cannot start.
pub(crate) fn read(
    config: &Config,
    natives: &[Box<dyn NativePlugin>],
) -> anyhow::Result<(Data, RegistryData)> {
    let blocks = super::read_blocks(&config.data_dir)?;
    let packs = crate::instance::data_packs::of(config);
    let mut refused = BTreeMap::<PluginId, Refusal>::new();
    loop {
        let off = refused.keys().cloned().collect();
        let plugins = declared_data(&config.plugins, natives, &off)?;
        let (data, problems) = build(config, blocks.clone(), Arc::clone(&packs), &plugins)?;
        if problems.is_empty() {
            let held = plugins.into_iter().map(|(id, p)| (id, p.files)).collect();
            return Ok((data, RegistryData { held, refused }));
        }
        for (id, (file, why)) in problems {
            tracing::warn!(
                plugin.id = %id,
                file.path = %file,
                exception.message = %why,
                "a plugin with a registry file that is wrong does not load"
            );
            let files = plugins.get(&id).map(|p| p.files.clone());
            let refusal = Refusal {
                files: files.unwrap_or_default(),
                why: format!("{file}: {why}"),
            };
            refused.insert(id, refusal);
        }
    }
}

/// As [`read`], for a reload with the block report and the plugin files of the start, and
/// the packs that it opened.
///
/// # Errors
///
/// As [`read`].
pub(crate) fn read_with(
    config: &Config,
    blocks: BlockRegistry,
    packs: Arc<Packs>,
    plugins: &BTreeMap<PluginId, Declared>,
) -> anyhow::Result<Data> {
    build(config, blocks, packs, plugins).map(|(data, _)| data)
}

/// The data with what the packs and `plugins` add, and what is wrong of the plugins.
fn build(
    config: &Config,
    blocks: BlockRegistry,
    packs: Arc<Packs>,
    plugins: &BTreeMap<PluginId, Declared>,
) -> anyhow::Result<(Data, Problems)> {
    let mut registries = super::load(&config.data_dir, &blocks)?;
    let candidates = added::read(&packs, &registries);
    let mut theirs = Added::of(plugins);
    let content = content(
        &config.data_dir,
        &blocks,
        &packs,
        &mut registries,
        candidates,
        &mut theirs,
    )?;
    let data = Data {
        blocks,
        registries,
        packs,
        content,
    };
    Ok((data, theirs.problems))
}

/// What is wrong of the files that `plugins` add, on an instance without data packs.
///
/// # Errors
///
/// A file of the vanilla data cannot be read.
pub(crate) fn check(
    data_dir: &Path,
    plugins: &BTreeMap<PluginId, Declared>,
) -> anyhow::Result<Problems> {
    let blocks = super::read_blocks(data_dir)?;
    let mut registries = super::load(data_dir, &blocks)?;
    let mut theirs = Added::of(plugins);
    let packs = Packs::default();
    content(
        data_dir,
        &blocks,
        &packs,
        &mut registries,
        Vec::new(),
        &mut theirs,
    )?;
    Ok(theirs.problems)
}

fn content(
    data_dir: &Path,
    blocks: &BlockRegistry,
    packs: &Packs,
    sync: &mut RegistrySync,
    from_packs: Vec<Candidate>,
    plugins: &mut Added<'_>,
) -> anyhow::Result<Arc<Content>> {
    plugins.overridden(&from_packs);
    // The last of an ID wins, so a pack's entry takes the place of a plugin's.
    let mut candidates = plugins.entries.clone();
    candidates.extend(from_packs);
    let mut vanilla = entries(sync);
    // A tag may name an entry that is added. One that is refused gets no number, so no
    // client is told of it.
    let asked: BTreeSet<(&str, &str)> = candidates
        .iter()
        .map(|c| (c.registry.as_str(), c.id.as_str()))
        .collect();
    // A registry that the data does not list, such as of villager trades, is not checked.
    let known = |registry: &str, id: &str| {
        let ids = vanilla.get(registry);
        // The dialogs of packs are no entries of the registry, but their tags name them.
        ids.is_none_or(|ids| ids.contains_key(id))
            || asked.contains(&(registry, id))
            || (registry == "dialog" && packs.has_dialog(id))
    };
    let version = data_dir.join(VERSION_NAME);
    let (mut content, tags) = super::files::recipes_and_tags(data_dir)
        .and_then(|files| {
            let tags = plugins.tags();
            Ok(Content::load_with(&version, &files, packs, &known, &tags)?)
        })
        .context("reading the tags and recipes: run `orewyn extract-data`")?;
    for (at, why) in tags {
        plugins.tag_refused(at, why);
    }
    let mut biomes = files_of(&candidates, "worldgen/biome", &vanilla);
    let mut enchantments = files_of(&candidates, "enchantment", &vanilla);
    let mut damage_types = files_of(&candidates, "damage_type", &vanilla);
    let mut paintings = files_of(&candidates, "painting_variant", &vanilla);
    for r in added::add(candidates, sync, &vanilla, &content, blocks)? {
        if !plugins.entry_refused(&r.registry, &r.id, &r.why) {
            added::left_out(&r.registry, &r.id, &r.why);
        }
    }
    vanilla = entries(sync);
    // One that was refused got no number.
    keep_numbered(&mut biomes, "worldgen/biome", &vanilla);
    keep_numbered(&mut enchantments, "enchantment", &vanilla);
    keep_numbered(&mut damage_types, "damage_type", &vanilla);
    keep_numbered(&mut paintings, "painting_variant", &vanilla);
    content.added_biomes = biomes;
    content.added_enchantments = enchantments;
    content.added_damage_types = damage_types;
    content.added_paintings = paintings;
    if content.tags.from_packs() != 0 {
        for registry in content.tags.registries() {
            let Some(ids) = vanilla.get(registry) else {
                continue;
            };
            let tags = content.tags.of(registry).map(|(tag, members)| {
                let members: BTreeSet<i32> = members
                    .iter()
                    .filter_map(|m| ids.get(&**m).copied())
                    .collect();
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
    let data_dir = data_dir.to_owned();
    let read = move || super::files::loot(&data_dir).map_err(|e| format!("{e:#}"));
    Arc::new(book.with_content(Arc::clone(content)).with_files(read))
}

fn set(sync: &mut RegistrySync, registry: String, tags: Vec<Tag>) {
    match sync.tags.iter_mut().find(|(name, _)| *name == registry) {
        Some((_, old)) => *old = tags,
        None => sync.tags.push((registry, tags)),
    }
}
