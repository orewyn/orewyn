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
pub use ping::{decide_event, decided, decides, on_ping, op, over, pinger, set, text};

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use orewyn_contracts::contracts::{HandleCheck, Registry};
use orewyn_contracts::{ContractCatalog, Manifest, resolve};
use orewyn_kernel::{
    EventSettings, Kernel, KernelConfig, KernelParts, PluginFault, PluginInstance, PluginSlot,
    SharedHandles, TickInput, TickOutput, TrapSignal, WorldLimits, Worlds,
};
use orewyn_model::model::{EdgeLink, WorldSet, edge_channel};

type Handler = Box<dyn FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send>;

/// A native plugin made of a closure.
pub struct Native {
    pub handler: Handler,
    pub traps: Arc<AtomicU32>,
    /// The kernel's, once it asked for one.
    pub signal: Option<TrapSignal>,
    /// Whether it has a tick system.
    pub ticks: bool,
}

impl PluginInstance for Native {
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        let out = (self.handler)(&input);
        if let Some(signal) = &self.signal
            && self.traps.load(Ordering::Relaxed) > 0
        {
            signal.store(true, Ordering::Relaxed);
        }
        out
    }

    fn ticks(&self) -> bool {
        self.ticks
    }

    fn take_traps(&mut self) -> u32 {
        self.traps.swap(0, Ordering::Relaxed)
    }

    fn report_traps(&mut self, signal: &TrapSignal) {
        self.signal = Some(Arc::clone(signal));
    }
}

pub fn manifest(id: &str, body: &str) -> Manifest {
    Manifest::parse(&format!("id = \"{id}\"\nversion = \"1.0.0\"\n{body}")).unwrap()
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
        signal: None,
        // The tests of queries look at their rows in every tick.
        ticks: !manifest.queries.is_empty(),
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

pub fn start(slots: Vec<PluginSlot>, traps_before_pause: u32) -> Running {
    start_in(slots, WorldSet::default(), traps_before_pause)
}

pub fn start_in(slots: Vec<PluginSlot>, world_set: WorldSet, traps_before_pause: u32) -> Running {
    start_full(
        slots,
        world_set,
        traps_before_pause,
        EventSettings::default(),
    )
}

pub fn start_full(
    slots: Vec<PluginSlot>,
    world_set: WorldSet,
    traps_before_pause: u32,
    events_settings: EventSettings,
) -> Running {
    let (parts, link) = parts_full(slots, world_set, traps_before_pause, events_settings);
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
    world_set: WorldSet,
    traps_before_pause: u32,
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
            entities: 1024,
        },
    ));
    let manifests: Vec<Manifest> = slots.iter().map(|s| Manifest::clone(&s.manifest)).collect();
    let graph = resolve(&manifests, &BTreeMap::new(), &Catalog).unwrap();
    let parts = KernelParts {
        commands: orewyn_kernel::CommandEnv::default(),
        events,
        slots,
        worlds,
        world_set,
        templates: orewyn_kernel::TemplateWorlds::default(),
        chunk_worlds: BTreeMap::new(),
        players: orewyn_kernel::PlayerSettings::default(),
        graph,
        registry,
        handles,
        config: KernelConfig {
            tick: Duration::from_millis(5),
            status_batch: 256,
            traps_before_pause,
            ..KernelConfig::default()
        },
        events_settings,
        recording: None,
        reload: None,
    };
    (parts, link)
}

/// The next command that changes the player's world. A join and a move send others too,
/// and each feature adds some.
pub async fn world_change(
    rx: &mut tokio::sync::mpsc::Receiver<orewyn_model::model::PlayerCommand>,
) -> Option<orewyn_model::model::PlayerCommand> {
    loop {
        match rx.recv().await {
            Some(command @ orewyn_model::model::PlayerCommand::Respawn(_)) => return Some(command),
            Some(_) => {}
            None => return None,
        }
    }
}

/// A sender of the plugin `t:p`.
pub fn by() -> orewyn_kernel::Sender<'static> {
    orewyn_kernel::Sender {
        plugin: "t:p",
        call: 0,
    }
}
