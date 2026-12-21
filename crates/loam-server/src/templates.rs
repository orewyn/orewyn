//! The templates of the config, and what temporary worlds are made from.

use std::sync::Arc;

use anyhow::{Context as _, bail};
use loam_config::Config;
use loam_kernel::{Settings, Template, TemplateWorlds};
use loam_world::{BlockRegistry, Dimension};

use crate::world_providers::{Shared, WorldProviders};

/// Opens every template, and loads the chunks of those with `preload`.
///
/// # Errors
///
/// A template whose storage does not exist or cannot open read-only, whose folder cannot be
/// read, or that is over `templates.max-chunks`.
pub(crate) fn open(
    config: &Config,
    providers: &WorldProviders,
    settings: Settings,
) -> anyhow::Result<TemplateWorlds> {
    let t = &config.templates;
    let mut out = TemplateWorlds {
        generators: providers.generators.clone(),
        lighting: providers.lightings.get("vanilla:lighting").cloned(),
        settings: Some(settings),
        max_chunks: t.max_chunks,
        ..TemplateWorlds::default()
    };
    for def in &t.templates {
        let storage = providers.storages.get(&def.storage).with_context(|| {
            format!(
                "template `{}` has `storage = \"{}\"`, but no plugin with that ID provides it",
                def.id, def.storage
            )
        })?;
        let template = Template::open(&def.id, Arc::clone(storage), &def.path, t.max_chunks)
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
pub(crate) fn settings(sh: &Shared<'_>, blocks: &Arc<BlockRegistry>) -> anyhow::Result<Settings> {
    let worlds = &sh.config.worlds;
    let Some(air) = blocks.state_id("minecraft:air", &[]) else {
        bail!("the block report has no `minecraft:air`");
    };
    Ok(Settings {
        dimension: Dimension::OVERWORLD,
        formats: sh.formats,
        air,
        blocks: Some(Arc::clone(blocks)),
        biome: sh.biomes.id("minecraft:plains").unwrap_or(0),
        view_distance: worlds.view_distance,
        unload_delay: u64::from(worlds.unload_delay),
        save_interval: u64::from(worlds.save_interval),
        job_budget: Some(sh.tick * u32::min(worlds.job_share, 100) / 100),
    })
}
