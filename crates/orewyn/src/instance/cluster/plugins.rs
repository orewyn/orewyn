//! The plugins of an instance with no worlds, a proxy or a service instance: a
//! kernel with no chunks and no players in play
//! ([ADR-0295](../../../../docs/adr/ADR-0295-plugins-on-a-proxy.md)).

use crate::clock::SystemClock;
use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context as _;

use crate::config::Config;
use crate::instance::metrics::Metrics;
use crate::instance::running::log_disabled;
use crate::instance::settings;
use crate::kernel::{CommandEnv, PlayerSettings};
use crate::model::access::Access;
use crate::model::{EdgeLink, Setting, edge_channel};
use crate::plugin::host::{Host, PipelineSettings};

/// No command runs on such a kernel. Its player limit is lifted: the game
/// instance checks its own.
fn commands() -> CommandEnv {
    let access = Access::default();
    access.live().set(Setting::MaxPlayers(u32::MAX));
    CommandEnv {
        replaying: false,
        access: Arc::new(access),
        ..CommandEnv::default()
    }
}

/// Loads the plugins that list the role of this instance and starts their tick
/// loop. The link raises their events. It blocks: it reads and compiles files.
pub(super) fn start(config: &Config, metrics: &Metrics) -> anyhow::Result<(Host, EdgeLink)> {
    // A login waits for one tick and the longest call of a plugin.
    let wait = config.tick_length + crate::instance::running::longest_call(config);
    let (link, events) = edge_channel(4096, 256, wait);
    let link = link.measured(metrics.instruments());
    let calls = super::calls::refused(&link, "only game instances call cluster contracts");
    let names = crate::instance::directory::of(config, Arc::new(SystemClock))?;
    let host = Host::start(
        &config.plugins,
        config.plugin_limits,
        &settings::world_set(config),
        Vec::new(),
        events,
        config.tick_length,
        PipelineSettings {
            events: &config.events,
            regions: config.regions,
            reload: config.reload,
            config_path: config.source.clone(),
            server_properties: config.server_properties.clone(),
            recording: None,
            chunk_worlds: BTreeMap::new(),
            templates: crate::kernel::TemplateWorlds::default(),
            generators: Vec::new(),
            mobs: Vec::new(),
            commands: commands(),
            players: PlayerSettings::default(),
            registry_data: crate::plugin::host::RegistryData::default(),
            services: settings::services(config, &link, names, calls, Arc::default(), None)?,
            loot: None,
            paths: None,
            facts: None,
        },
    )
    .context("starting the plugins")?;
    log_disabled(&host);
    metrics.of_plugins(&host.stats());
    Ok((host, link))
}
