//! The templates of the config, and what temporary worlds are made from.

use std::path::PathBuf;
use std::sync::Arc;

use crate::kernel::{SavedWorlds, Settings, Template, TemplateWorlds};
use crate::model::values::SavedValues;
use crate::plugin::{Part, Parts};
use crate::storage::anvil::AnvilValues;
use anyhow::Context as _;
use orewyn_shared::world::DimensionType;

use crate::instance::vanilla::read_dimension_type;
use crate::instance::world_providers::{Shared, WorldProviders};

/// Opens every template, and loads the chunks of those with `preload`.
///
/// # Errors
///
/// A template whose storage does not exist or cannot open read-only, whose folder cannot be
/// read, or that is over `templates.max-chunks`.
pub(crate) fn open(
    sh: &Shared<'_>,
    providers: &WorldProviders,
    replay: bool,
) -> anyhow::Result<TemplateWorlds> {
    let t = &sh.config.templates;
    let dimension = read_dimension_type(&sh.config.data_dir, DimensionType::OVERWORLD)?;
    let mut out = TemplateWorlds {
        generators: providers.generators.clone(),
        lighting: providers.lightings.get("vanilla:lighting").cloned(),
        settings: Some(settings(sh, &dimension)?),
        blocks: providers.blocks.clone(),
        physics: providers
            .physics
            .get(crate::instance::first_party::PHYSICS)
            .cloned(),
        max_chunks: t.max_chunks,
        exporter: Some(Arc::new(crate::instance::export::FileExporter {
            data_dir: sh.config.data_dir.clone(),
            blocks: Arc::clone(sh.blocks),
            biomes: sh.biomes.clone(),
            worlds: sh.config.worlds.clone(),
        })),
        saved: saved(sh, providers, &dimension, replay),
        ..TemplateWorlds::default()
    };
    for def in &t.templates {
        let storage = providers.storages.get(&def.storage).with_context(|| {
            format!(
                "template `{}` has `storage = \"{}\"`, but no plugin with that ID provides it",
                def.id, def.storage
            )
        })?;
        let template = Template::open(
            &def.id,
            Arc::clone(storage),
            &def.path,
            &dimension,
            t.max_chunks,
        )
        .map_err(anyhow::Error::msg)?;
        if def.preload {
            template.preload().map_err(anyhow::Error::msg)?;
        }
        tracing::info!(
            minecraft.world.template.id = %def.id,
            minecraft.world.chunk.count = template.positions().len(),
            "template open"
        );
        out.templates.insert(def.id.clone(), Arc::new(template));
    }
    Ok(out)
}

fn values(folder: PathBuf, dimension: String, writes: bool) -> Arc<dyn SavedValues> {
    Arc::new(AnvilValues {
        folder,
        dimension,
        read_only: !writes,
    })
}

/// The saved worlds of plugins, stored by the first-party Anvil storage.
fn saved(
    sh: &Shared<'_>,
    providers: &WorldProviders,
    dimension: &DimensionType,
    replay: bool,
) -> Option<SavedWorlds> {
    let worlds = &sh.config.worlds;
    let storage = providers
        .storages
        .get(crate::instance::first_party::ANVIL)?;
    let storage = if replay {
        crate::instance::replay::detached::worlds(Arc::clone(storage))
    } else {
        Arc::clone(storage)
    };
    let taken: Vec<PathBuf> = (worlds.worlds.iter().map(|w| &w.path))
        .chain(sh.config.templates.templates.iter().map(|t| &t.path))
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect();
    (worlds.max_saved > 0).then(|| {
        SavedWorlds::open(
            worlds.saved_folder.clone().into(),
            worlds.max_saved,
            storage,
            dimension.clone(),
            values,
            !replay,
            &taken,
        )
    })
}

/// How the chunks of a world load, from the `[worlds]` table.
pub(crate) fn settings(sh: &Shared<'_>, dimension: &DimensionType) -> anyhow::Result<Settings> {
    let worlds = &sh.config.worlds;
    let air = sh
        .blocks
        .state_id("minecraft:air", &[])
        .context("the block report has no `minecraft:air`")?;
    Ok(Settings {
        dimension: dimension.extent,
        dimension_type: dimension.id.clone(),
        formats: sh.formats,
        air,
        blocks: Some(Arc::clone(sh.blocks)),
        biome: sh.biomes.id("minecraft:plains").unwrap_or(0),
        view_distance: worlds.view_distance,
        unload_delay: u64::from(worlds.unload_delay),
        save_interval: u64::from(worlds.save_interval),
        read_only: false,
        lights_portals: Parts::of(&sh.config.plugins.toggles)?.on(Part::Portals),
        // The test harness holds the loop at its ticks, so it needs the chunks of a tick to
        // be the same on any machine (ADR-0723).
        beside_ticks: !sh.config.regions.held_start,
        max_chained_neighbor_updates: worlds.max_chained_neighbor_updates,
    })
}
