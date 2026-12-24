//! The templates of the config, and what temporary worlds are made from.

use std::sync::Arc;

use crate::kernel::{Settings, Template, TemplateWorlds};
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
pub(crate) fn open(sh: &Shared<'_>, providers: &WorldProviders) -> anyhow::Result<TemplateWorlds> {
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
        })),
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
        tracing::info!(template = %def.id, chunks = template.positions().len(), "template open");
        out.templates.insert(def.id.clone(), Arc::new(template));
    }
    Ok(out)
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
        job_budget: Some(sh.tick * u32::min(worlds.job_share, 100) / 100),
    })
}
