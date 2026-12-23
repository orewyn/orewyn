//! What plugins can ask of worlds: the shared directory of worlds and
//! players, the queue of changes that the kernel applies once a tick, and
//! the message bus
//! ([ADR 0034](../../../docs/adr/0034-worlds-as-store-partitions.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, RwLock};

use orewyn_contracts::Handle;

use crate::handles::{SharedHandles, Target};
use crate::store::EntityId;

/// One world in the directory.
#[derive(Debug, Clone)]
pub struct WorldRow {
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
    /// Whether the config made it (it lives as long as the instance).
    pub persistent: bool,
    /// Players in it.
    pub players: u32,
    /// Its handle.
    pub handle: Handle,
    /// Whether it is a copy of a template.
    pub copy: bool,
}

#[derive(Debug, Default)]
struct Directory {
    worlds: BTreeMap<String, WorldRow>,
    player_world: BTreeMap<EntityId, String>,
    /// The region of each player, as of the start of this tick.
    player_region: BTreeMap<EntityId, (String, u64)>,
    /// What plugins can read about each player's client.
    player_client: BTreeMap<EntityId, ClientRow>,
}

/// The copy that makes a request: its plugin, world and region. Requests
/// from different copies are put in the order of their senders, so the
/// order does not depend on which thread ran first.
#[derive(Debug, Clone, Copy)]
pub struct Sender<'a> {
    /// The plugin.
    pub plugin: &'a str,
    /// The world of the copy; `None` at instance scope.
    pub world: Option<&'a str>,
    /// The region key of the copy; 0 below region scope.
    pub region: u64,
}

/// A message on the bus, as the sender gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The plugin that sent it; only copies of this plugin receive it.
    pub plugin: String,
    /// The world of the sending copy.
    pub from: String,
    /// The region of the sending copy; 0 below region scope.
    pub from_region: u64,
    /// The world of the receiving copy.
    pub to: String,
    /// The region of the receiving copy; 0 below region scope.
    pub to_region: u64,
    /// The sender's sequence number.
    pub seq: u64,
    /// The bytes.
    pub payload: Vec<u8>,
}

#[derive(Debug, Default)]
struct Queue {
    ops: Vec<((String, String, u64, u64), Op)>,
    op_seq: BTreeMap<(String, String, u64), u64>,
    /// Worlds that this tick creates, and whether each is a copy of a template.
    pending: BTreeMap<String, bool>,
    bus: Vec<Sent>,
    seq: BTreeMap<(String, String, u64), u64>,
    this_tick: BTreeMap<(String, String, u64), u32>,
    tickets: BTreeMap<(String, String, u64), u64>,
    /// The jobs of each plugin that have no answer yet.
    jobs: BTreeMap<(String, Job), u32>,
    /// The HTTP requests that wait for a response, by number, with their plugin.
    http: BTreeMap<u64, (String, orewyn_model::HttpAnswer)>,
    /// The number of the last HTTP request.
    http_last: u64,
    /// The NPCs that each plugin has or asked for.
    npcs: std::collections::BTreeSet<NpcKey>,
}

/// Limits of the bus and of the world count.
#[derive(Debug, Clone, Copy)]
pub struct WorldLimits {
    /// Most worlds, persistent and temporary.
    pub max_worlds: usize,
    /// Largest bus payload in bytes.
    pub bus_payload: usize,
    /// Most bus messages that one copy sends in one tick.
    pub bus_per_tick: u32,
}

/// The worlds, shared between the kernel thread and the plugin host.
#[derive(Debug)]
pub struct Worlds {
    handles: SharedHandles,
    default: String,
    limits: WorldLimits,
    dir: RwLock<Directory>,
    queue: Mutex<Queue>,
    /// The folder of each plugin ID.
    folders: RwLock<BTreeMap<String, PluginFolder>>,
    /// The chunks that plugins read, published by the kernel.
    chunks: RwLock<blocks::Snapshot>,
    /// The chunks that `fetch` brought, for the reads of one tick.
    fetched: RwLock<blocks::Snapshot>,
    /// The block states, for the names that plugins use.
    registry: RwLock<Option<std::sync::Arc<orewyn_world::BlockRegistry>>>,
    /// How block entities are stored; unset where no storage does.
    format: RwLock<Option<std::sync::Arc<dyn orewyn_model::item::ContainerFormat>>>,
    /// The templates and generators that temporary worlds can name.
    catalog: RwLock<Catalog>,
    /// The operator level that each named permission needs.
    permissions: RwLock<BTreeMap<String, u8>>,
    /// The time of day of each world.
    day_times: RwLock<BTreeMap<String, u64>>,
    /// What can search each world for structures.
    searchable: RwLock<BTreeMap<String, Searchable>>,
    /// The physics of each world that has one.
    physics: RwLock<collide::Physics>,
    /// Which worlds storage is written for, and the exports.
    storage: Mutex<storage::Storage>,
    /// Each item name with its ID, for menus.
    items: RwLock<std::sync::Arc<BTreeMap<String, i32>>>,
}

pub(super) fn lock_err() -> String {
    "the world service is unavailable".to_owned()
}

impl Worlds {
    /// An empty directory.
    #[must_use]
    pub fn new(handles: SharedHandles, default: String, limits: WorldLimits) -> Self {
        Self {
            handles,
            default,
            limits,
            dir: RwLock::default(),
            queue: Mutex::default(),
            folders: RwLock::default(),
            chunks: RwLock::default(),
            fetched: RwLock::default(),
            registry: RwLock::default(),
            format: RwLock::default(),
            catalog: RwLock::default(),
            items: RwLock::default(),
            searchable: RwLock::default(),
            physics: RwLock::default(),
            permissions: RwLock::default(),
            day_times: RwLock::default(),
            storage: Mutex::default(),
        }
    }

    /// The handle table.
    #[must_use]
    pub const fn handles(&self) -> &SharedHandles {
        &self.handles
    }

    /// The ID of the default world.
    #[must_use]
    pub fn default_world(&self) -> &str {
        &self.default
    }

    // ---- reads, for plugins ----

    /// Every world ID, in order.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        self.dir
            .read()
            .map(|d| d.worlds.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// The row of a world by ID.
    #[must_use]
    pub fn row(&self, id: &str) -> Option<WorldRow> {
        self.dir.read().ok()?.worlds.get(id).cloned()
    }

    /// The row of a world by handle.
    #[must_use]
    pub fn row_of(&self, handle: Handle) -> Option<(String, WorldRow)> {
        let id = self.handles.resolve_world(handle)?;
        self.row(&id).map(|r| (id, r))
    }

    /// The world and region key of the player that a handle names, as of
    /// the start of this tick. `None` for a world handle, a stale handle,
    /// or a player who is in no region.
    #[must_use]
    pub fn region_of(&self, handle: Handle) -> Option<(String, u64)> {
        match self.handles.target(handle)? {
            Target::Entity(e) => self.dir.read().ok()?.player_region.get(&e).cloned(),
            Target::World(_) => None,
        }
    }

    /// The world ID that a handle belongs to: a world handle's own world, or
    /// the current world of a player handle.
    #[must_use]
    pub fn world_of(&self, handle: Handle) -> Option<String> {
        match self.handles.target(handle)? {
            Target::World(w) => Some(w),
            Target::Entity(e) => self.dir.read().ok()?.player_world.get(&e).cloned(),
        }
    }
}

mod blocks;
mod clients;
mod collide;
mod copies;
mod entities;
mod http;
mod npcs;
mod op;
pub use copies::{Catalog, check_template_path};
pub use op::{Fetch, Op};
mod fetch;
mod items;
mod jobs;
mod permissions;
mod settings;
pub use settings::PluginFolder;
mod scene;
mod structures;
pub use clients::{ClientOp, ClientRow};
pub use collide::BoxMove;
pub use jobs::Job;
pub use npcs::NpcKey;
pub use scene::Scene;
pub use structures::Searchable;
mod kernel_side;
pub(crate) use kernel_side::sort_bus;
mod requests;
mod storage;
pub use storage::{ExportRequest, MAX_STORED_CHUNKS};
