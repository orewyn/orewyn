//! A kernel with native test plugins, and an edge end to talk to it.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses some helpers"
)]

mod ping;
#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use ping::{decide_event, decided, on_ping, op, over, set, text};

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use loam_contracts::{Handle, HandleCheck, Registry};
use loam_kernel::{
    EventSettings, Kernel, KernelConfig, KernelParts, PluginFault, PluginInstance, PluginSlot,
    SharedHandles, TickInput, TickOutput, WorldLimits, WorldPlugin, Worlds,
};
use loam_model::{
    ConnectionInfo, EdgeLink, PlayerProfile, StatusDecision, StatusRequest, StatusView, Text,
    WorldSet, edge_channel,
};
use loam_plugin::{ContractCatalog, Manifest, resolve};
use uuid::Uuid;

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
    Manifest::parse(&format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{body}"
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
    let kernel = Kernel::start(KernelParts {
        events,
        slots,
        world_plugins,
        worlds: Arc::clone(&worlds),
        world_set,
        graph,
        registry: Arc::clone(&registry),
        handles: handles.clone(),
        config: KernelConfig {
            tick: Duration::from_millis(5),
            status_batch: 256,
            traps_before_disable,
            max_copies: 256,
            max_players: 20,
        },
        events_settings,
    })
    .unwrap();
    Running {
        kernel,
        link,
        handles,
        registry,
        worlds,
    }
}

pub fn view() -> StatusView {
    StatusView {
        motd: Text::plain("default"),
        version_name: "v".to_owned(),
        protocol: 1,
        online: 0,
        max: 20,
        sample: Vec::new(),
        favicon: None,
    }
}

pub fn request() -> StatusRequest {
    StatusRequest {
        connection: ConnectionInfo {
            protocol: 1,
            host: "localhost".to_owned(),
            port: 25565,
            remote_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        },
        online: 0,
        defaults: view(),
    }
}

pub fn join(link: &EdgeLink, name: &str) -> Uuid {
    join_rx(link, name).0
}

pub fn join_rx(
    link: &EdgeLink,
    name: &str,
) -> (Uuid, tokio::sync::mpsc::Receiver<loam_model::PlayerCommand>) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let uuid = Uuid::from_u128(u128::from(NEXT.fetch_add(1, Ordering::Relaxed)));
    let rx = link.joined(
        PlayerProfile {
            uuid,
            name: name.to_owned(),
        },
        request().connection,
    );
    (uuid, rx)
}

pub async fn ping(link: &EdgeLink) -> StatusDecision {
    link.status(request()).await
}

pub fn motd(text: &str) -> StatusDecision {
    StatusDecision {
        motd: Some(Text::plain(text)),
        ..StatusDecision::default()
    }
}

/// The rows of the plugin's first query, shared with the test.
pub type Seen = Arc<Mutex<Vec<Vec<u8>>>>;

pub fn handle_of(bytes: &[u8]) -> Vec<Handle> {
    bytes
        .chunks_exact(8)
        .map(|c| Handle::from_bytes(c.try_into().unwrap()))
        .collect()
}

/// Waits until `f` is true, for at most five seconds.
pub async fn until(mut f: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the condition never became true");
}
