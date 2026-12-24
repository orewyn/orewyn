//! A kernel with native test plugins, and an edge end to talk to it.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses some helpers"
)]

mod links;
mod ping;
#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use links::*;
#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use ping::{decide_event, decided, on_ping, op, over, set, text};

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use orewyn::kernel::{
    EventSettings, Kernel, KernelConfig, KernelParts, PluginFault, PluginInstance, PluginSlot,
    SharedHandles, TickInput, TickOutput, WorldLimits, WorldPlugin, Worlds,
};
use orewyn::model::{EdgeLink, WorldSet, edge_channel};
use orewyn::plugin::contracts::{HandleCheck, Registry};
use orewyn::plugin::{ContractCatalog, Manifest, resolve};

type Handler = Box<dyn FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send>;

/// A native plugin made of a closure.
pub struct Native {
    pub handler: Handler,
    pub traps: Arc<AtomicU32>,
}

impl PluginInstance for Native {
    fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
        (self.handler)(input)
    }

    fn take_traps(&mut self) -> u32 {
        self.traps.swap(0, Ordering::Relaxed)
    }
}

pub fn manifest(id: &str, body: &str) -> Manifest {
    // A plugin that provides an engine contract is a foundation and an extension.
    let kind = if body.contains("test:greeter/api\" = \"1\"\n") && body.starts_with("[provides]") {
        "[\"foundation\", \"extension\"]"
    } else {
        "\"extension\""
    };
    Manifest::parse(&format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = {kind}\n{body}"
    ))
    .unwrap()
}

pub fn plugin(
    manifest: Manifest,
    handler: impl FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send + 'static,
) -> (PluginSlot, Arc<AtomicU32>) {
    plugin_with_traps(manifest, Arc::new(AtomicU32::new(0)), handler)
}

/// A plugin whose trap counter the handler can also raise.
pub fn plugin_with_traps(
    manifest: Manifest,
    traps: Arc<AtomicU32>,
    handler: impl FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send + 'static,
) -> (PluginSlot, Arc<AtomicU32>) {
    let native = Native {
        handler: Box::new(handler),
        traps: Arc::clone(&traps),
    };
    (PluginSlot::new(manifest, Box::new(native)), traps)
}

struct Catalog;

impl ContractCatalog for Catalog {
    fn exclusive(&self, _: &str) -> Option<bool> {
        Some(true)
    }
}

pub struct Running {
    pub kernel: Kernel,
    pub link: EdgeLink,
    pub handles: SharedHandles,
    pub registry: Arc<Registry>,
    pub worlds: Arc<Worlds>,
}

pub fn start(slots: Vec<PluginSlot>, traps_before_disable: u32) -> Running {
    start_in(slots, Vec::new(), WorldSet::default(), traps_before_disable)
}

pub fn start_in(
    slots: Vec<PluginSlot>,
    world_plugins: Vec<WorldPlugin>,
    world_set: WorldSet,
    traps_before_disable: u32,
) -> Running {
    start_full(
        slots,
        world_plugins,
        world_set,
        traps_before_disable,
        EventSettings::default(),
    )
}

pub fn start_full(
    slots: Vec<PluginSlot>,
    world_plugins: Vec<WorldPlugin>,
    world_set: WorldSet,
    traps_before_disable: u32,
    events_settings: EventSettings,
) -> Running {
    let (parts, link) = parts_full(
        slots,
        world_plugins,
        world_set,
        traps_before_disable,
        events_settings,
    );
    let (handles, registry, worlds) = (
        parts.handles.clone(),
        Arc::clone(&parts.registry),
        Arc::clone(&parts.worlds),
    );
    let kernel = Kernel::start(parts).unwrap();
    Running {
        kernel,
        link,
        handles,
        registry,
        worlds,
    }
}

/// The parts of a kernel and the edge's end of its queues.
pub fn parts_full(
    slots: Vec<PluginSlot>,
    world_plugins: Vec<WorldPlugin>,
    world_set: WorldSet,
    traps_before_disable: u32,
    events_settings: EventSettings,
) -> (KernelParts, EdgeLink) {
    let (link, events) = edge_channel(4096, 64, Duration::from_secs(5));
    let handles = SharedHandles::new();
    let check: Arc<dyn HandleCheck> = Arc::new(handles.clone());
    let registry = Arc::new(Registry::new(check));
    let worlds = Arc::new(Worlds::new(
        handles.clone(),
        world_set.default.clone(),
        WorldLimits {
            max_worlds: world_set.max,
            bus_payload: 64 * 1024,
            bus_per_tick: 1024,
        },
    ));
    let manifests: Vec<Manifest> = slots
        .iter()
        .map(|s| s.manifest.clone())
        .chain(world_plugins.iter().map(|w| w.manifest.clone()))
        .collect();
    let graph = resolve(&manifests, &BTreeMap::new(), &Catalog).unwrap();
    let parts = KernelParts {
        commands: orewyn::kernel::CommandEnv::default(),
        events,
        slots,
        world_plugins,
        worlds,
        world_set,
        templates: orewyn::kernel::TemplateWorlds::default(),
        chunk_worlds: BTreeMap::new(),
        players: orewyn::kernel::PlayerSettings::default(),
        graph,
        registry,
        handles,
        config: KernelConfig {
            tick: Duration::from_millis(5),
            status_batch: 256,
            traps_before_disable,
            max_copies: 256,
            max_players: 20,
            ..KernelConfig::default()
        },
        events_settings,
        recording: None,
        reload: None,
    };
    (parts, link)
}

/// The next command that is not one that a join sends, such as the command tree.
pub async fn world_change(
    rx: &mut tokio::sync::mpsc::Receiver<orewyn::model::PlayerCommand>,
) -> Option<orewyn::model::PlayerCommand> {
    loop {
        match rx.recv().await {
            Some(
                orewyn::model::PlayerCommand::CommandTree(_)
                | orewyn::model::PlayerCommand::OperatorLevel(_)
                | orewyn::model::PlayerCommand::Time { .. }
                | orewyn::model::PlayerCommand::Border(_),
            ) => {}
            other => return other,
        }
    }
}

/// A sender of the plugin `t:p`.
pub fn by(world: Option<&str>) -> orewyn::kernel::Sender<'_> {
    orewyn::kernel::Sender {
        plugin: "t:p",
        world,
        region: 0,
    }
}
