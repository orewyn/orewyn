//! The plugins of a proxy: a kernel with no chunks and no players in play,
//! which raises the login of each new player
//! ([ADR i0269](../../../../../docs/adr/i0269-plugins-on-a-proxy.md)).

use std::collections::BTreeMap;

use anyhow::Context as _;

use crate::config::Config;
use crate::instance::running::{TICK, log_disabled};
use crate::instance::{settings, vanilla};
use crate::kernel::{CommandEnv, PlayerSettings};
use crate::model::{EdgeLink, edge_channel};
use crate::plugin::host::{Host, PipelineSettings};

/// Loads the plugins that list the role `proxy` and starts their tick loop.
/// The link raises their events. It blocks: it reads and compiles files.
pub(super) fn start(config: &Config) -> anyhow::Result<(Host, EdgeLink)> {
    // A login waits for one tick and the longest call of a plugin.
    let wait = TICK + crate::instance::running::longest_call(config);
    let (link, events) = edge_channel(4096, 256, wait);
    let host = Host::start(
        &config.plugins,
        config.plugin_limits,
        &settings::world_set(config),
        Vec::new(),
        events,
        TICK,
        PipelineSettings {
            // The game instance checks its player limit.
            max_players: u32::MAX,
            events: &config.events,
            regions: config.regions,
            reload: config.reload,
            config_path: config.source.clone(),
            recording: None,
            chunk_worlds: BTreeMap::new(),
            templates: crate::kernel::TemplateWorlds::default(),
            generators: Vec::new(),
            commands: CommandEnv::default(),
            players: PlayerSettings::default(),
            services: settings::services(config, &link)?,
            loot: None,
            path_report: vanilla::path_report(&config.data_dir),
            facts: None,
        },
    )
    .context("starting the plugins of the proxy")?;
    log_disabled(&host);
    Ok((host, link))
}
