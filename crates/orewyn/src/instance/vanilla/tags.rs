//! The tags and recipes of the data packs on top of vanilla's, and the tags that clients are
//! sent.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_datapack::{Content, Packs};

use crate::config::Cluster;
use crate::config::Config;
use crate::instance::vanilla::added;
use crate::instance::vanilla::plugins::{Added, Problems};
use crate::model::RegistrySync;
use crate::plugin::PluginId;
use crate::plugin::host::{Declared, NativePlugin, Refusal, RegistryData, declared_data};
use crate::version::VERSION_NAME;
use orewyn_model::model::Tag;
use orewyn_registry::Candidate;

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

/// Reads the registries, opens the packs of the default world and merges their tags,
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
    let packs = crate::instance::data_packs::of(config);
    let mut refused = BTreeMap::<PluginId, Refusal>::new();
    loop {
        let off = refused.keys().cloned().collect();
        let plugins = declared_data(&config.plugins, natives, &off)?;
        let (data, problems) = build(config, Arc::clone(&packs), &plugins)?;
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

/// As [`read`], for a reload with the packs that it opened and the plugin files of the start.
///
/// # Errors
///
/// As [`read`].
pub(crate) fn read_with(
    config: &Config,
    packs: Arc<Packs>,
    plugins: &BTreeMap<PluginId, Declared>,
) -> anyhow::Result<Data> {
    build(config, packs, plugins).map(|(data, _)| data)
}

/// The data with what the packs and `plugins` add, and what is wrong of the plugins.
fn build(
    config: &Config,
    packs: Arc<Packs>,
    plugins: &BTreeMap<PluginId, Declared>,
) -> anyhow::Result<(Data, Problems)> {
    let mut registries = super::load(&config.data_dir)?;
    let mut candidates = added::read(&packs, &registries);
    let mut theirs = Added::of(plugins);
    if matches!(config.cluster, Cluster::Game { .. })
        && !(candidates.is_empty() && plugins.is_empty())
    {
        tracing::warn!(
            exception.message = "a proxy is not sent added entries yet",
            "the added entries are left out"
        );
        candidates.clear();
        theirs = Added::default();
    }
    let content = content(
        &config.data_dir,
        &packs,
        &mut registries,
        candidates,
        &mut theirs,
    )?;
    let data = Data {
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
    let mut registries = super::load(data_dir)?;
    let mut theirs = Added::of(plugins);
    let packs = Packs::default();
    content(data_dir, &packs, &mut registries, Vec::new(), &mut theirs)?;
    Ok(theirs.problems)
}

fn content(
    data_dir: &Path,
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
    let (content, tags) = Content::load_with(&version, packs, &known, &plugins.tags())
        .context("reading the tags and recipes: run `cargo xtask extract-data`")?;
    for (at, why) in tags {
        plugins.tag_refused(at, why);
    }
    for r in added::add(candidates, sync, &vanilla, &content, data_dir)? {
        if !plugins.entry_refused(&r.registry, &r.id, &r.why) {
            added::left_out(&r.registry, &r.id, &r.why);
        }
    }
    vanilla = entries(sync);
    if content.tags.from_packs() != 0 {
        for registry in content.tags.registries() {
            let Some(ids) = vanilla.get(registry) else {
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
