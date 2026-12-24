//! The plugins of a proxy: a kernel with no chunks and no players in play,
//! which raises the login of each new player
//! ([ADR i0269](../../../../../docs/adr/i0269-plugins-on-a-proxy.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context as _;

use crate::config::Config;
use crate::instance::running::{TICK, log_disabled};
use crate::instance::{settings, vanilla};
use crate::kernel::{CommandEnv, PlayerSettings};
use crate::model::access::Access;
use crate::model::{EdgeLink, Setting, edge_channel};
use crate::plugin::host::{Host, PipelineSettings};

/// No command runs on a proxy's kernel. Its player limit is lifted: the game
/// instance checks its own.
fn commands() -> CommandEnv {
    let access = Access::default();
    access.live().set(Setting::MaxPlayers(u32::MAX));
    CommandEnv {
        access: Arc::new(access),
        ..CommandEnv::default()
    }
}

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
            events: &config.events,
            regions: config.regions,
            reload: config.reload,
            config_path: config.source.clone(),
            recording: None,
            chunk_worlds: BTreeMap::new(),
            templates: crate::kernel::TemplateWorlds::default(),
            generators: Vec::new(),
            commands: commands(),
            players: PlayerSettings::default(),
            services: settings::services(config, &link, crate::instance::directory::of(config)?)?,
            loot: None,
            path_report: vanilla::path_report(&config.data_dir),
            facts: None,
        },
    )
    .context("starting the plugins of the proxy")?;
    log_disabled(&host);
    Ok((host, link))
}
