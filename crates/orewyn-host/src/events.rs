//! The event settings of the config, checked against the plugins, and the
//! conflict report ([ADR-0039](../../docs/adr/ADR-0039-the-global-rank-list.md)).

use std::collections::BTreeMap;

use crate::config::{EventSettings, PluginSettings};
use crate::kernel::EventSettings as KernelEvents;
use crate::kernel::events::inspector::InspectorSettings;
use crate::plugin::{Band, Manifest, PluginId, Report, Resolved, conflict_report};

use crate::plugin::host::error::BootError;

/// What the path data is made from.
pub struct PathData {
    /// The path report of the vanilla data.
    pub report: std::path::PathBuf,
    /// The block states that the report numbers.
    pub blocks: std::sync::Arc<orewyn_shared::world::BlockRegistry>,
    /// The tags of vanilla with those of the world's packs.
    pub content: std::sync::Arc<orewyn_datapack::Content>,
}

impl PathData {
    /// The report that `cargo xtask extract-data` wrote in `data_dir`.
    #[must_use]
    pub fn new(
        data_dir: &std::path::Path,
        blocks: &std::sync::Arc<orewyn_shared::world::BlockRegistry>,
        content: &std::sync::Arc<orewyn_datapack::Content>,
    ) -> Self {
        let version = data_dir.join(crate::version::VERSION_NAME);
        Self {
            report: version.join("reports/path.json"),
            blocks: std::sync::Arc::clone(blocks),
            content: std::sync::Arc::clone(content),
        }
    }
}

/// What the pipeline needs from the config.
pub struct PipelineSettings<'a> {
    /// The `[events]` table.
    pub events: &'a EventSettings,
    /// The `[regions]` and `[tick]` tables.
    pub regions: crate::config::RegionSettings,
    /// The `[plugin-reload]` table.
    pub reload: crate::config::ReloadSettings,
    /// The config file, which a reload reads again; `None` watches the plugin directory only.
    pub config_path: Option<std::path::PathBuf>,
    /// The `server.properties` that the start joined with that file.
    pub server_properties: Option<crate::config::ServerProperties>,
    /// Where to record the ticks, if anywhere.
    pub recording: Option<crate::kernel::replay::RecordingRequest>,
    /// The worlds that load chunks, with their providers.
    pub chunk_worlds: BTreeMap<String, crate::kernel::ChunkWorld>,
    /// What temporary worlds are made from.
    pub templates: crate::kernel::TemplateWorlds,
    /// Generators that are WebAssembly plugins: each is bound to its plugin once the plugins load.
    pub generators: Vec<std::sync::Arc<crate::plugin::host::wasm_generator::WasmGenerator>>,
    /// Mobs that are plugins, each with a world that names it: bound once the plugins load.
    pub mobs: Vec<(std::sync::Arc<crate::plugin::host::WasmMobs>, String)>,
    /// The settings of the commands and what they act on.
    pub commands: crate::kernel::CommandEnv,
    /// The rules of players: game modes and view distance.
    pub players: crate::kernel::PlayerSettings,
    /// The database and the structure search, which answer in a later tick.
    pub services: std::sync::Arc<crate::plugin::host::HostServices>,
    /// The loot tables, for `host:loot`.
    pub loot: Option<std::sync::Arc<dyn orewyn_shared::world::loot::LootBook>>,
    /// What `host:paths` and walking mobs read; `None` without chunk worlds.
    pub paths: Option<PathData>,
    /// The facts of blocks and items, for `host:registry`.
    pub facts: Option<std::sync::Arc<dyn orewyn_shared::world::facts::Facts>>,
    /// What the start made of the registry entries of the plugins.
    pub registry_data: crate::plugin::host::RegistryData,
}

/// The bands that the config sets and the rank list, as plugin IDs.
///
/// # Errors
///
/// A key that is not a plugin ID, or a band that does not exist.
pub fn bands_and_rank(
    settings: &PluginSettings,
    events: &EventSettings,
) -> Result<(BTreeMap<PluginId, Band>, Vec<PluginId>), BootError> {
    let bad = |reason: String| {
        BootError::Config(crate::plugin::ManifestError::Invalid {
            plugin: "config".to_owned(),
            reason,
        })
    };
    let mut bands = BTreeMap::new();
    for (id, text) in &settings.bands {
        let pid: PluginId = id.parse().map_err(BootError::Config)?;
        let parsed: Band = text
            .parse()
            .map_err(|e: String| bad(format!("[plugins.\"{id}\"] band: {e}")))?;
        bands.insert(pid, parsed);
    }
    let rank = events
        .rank
        .iter()
        .map(|id| {
            id.parse::<PluginId>()
                .map_err(|_| bad(format!("events.rank: `{id}` is not a plugin ID")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((bands, rank))
}

/// The report for the plugins that will run.
///
/// # Errors
///
/// Bad band or rank settings.
pub fn report(
    manifests: &[Manifest],
    graph: &Resolved,
    settings: &PluginSettings,
    events: &EventSettings,
) -> Result<Report, BootError> {
    let (bands, rank) = bands_and_rank(settings, events)?;
    let on: Vec<&Manifest> = manifests
        .iter()
        .filter(|m| graph.enabled.contains(&m.id))
        .collect();
    Ok(conflict_report(&on, &bands, &rank))
}

/// The kernel's event settings.
///
/// # Errors
///
/// Bad band or rank settings.
pub fn kernel_settings(
    settings: &PluginSettings,
    events: &EventSettings,
) -> Result<KernelEvents, BootError> {
    let (bands, rank) = bands_and_rank(settings, events)?;
    Ok(KernelEvents {
        max_child_depth: events.max_child_depth,
        rank,
        bands,
        inspector: InspectorSettings {
            enabled: events.inspector_enabled,
            path: events.inspector_path.clone(),
            max_mib: events.inspector_max_mib,
        },
    })
}
