//! What plugins can ask of worlds: the shared directory of worlds and
//! players, the queue of changes that the kernel applies once a tick, and
//! the message bus
//! ([ADR 0034](../../../docs/adr/0034-worlds-as-store-partitions.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, RwLock};

use crate::plugin::contracts::Handle;

use crate::kernel::handles::SharedHandles;
use crate::kernel::store::EntityId;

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
    /// Whether it is a saved world.
    pub saved: bool,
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

#[derive(Debug, Default)]
struct Queue {
    ops: Vec<((String, String, u64, u64), Op)>,
    op_seq: BTreeMap<(String, String, u64), u64>,
    /// Worlds that this tick creates, and whether each is a copy of a template.
    pending: BTreeMap<String, bool>,
    /// The saved worlds that this tick makes.
    saving: std::collections::BTreeSet<String>,
    bus: Vec<Sent>,
    seq: BTreeMap<(String, String, u64), u64>,
    this_tick: BTreeMap<(String, String, u64), u32>,
    tickets: BTreeMap<(String, String, u64), u64>,
    /// The jobs of each plugin that have no answer yet.
    jobs: BTreeMap<(String, Job), u32>,
    /// The HTTP requests that wait for a response, by number, with their plugin.
    http: BTreeMap<u64, (String, crate::model::HttpAnswer)>,
    /// The number of the last HTTP request.
    http_last: u64,
    /// The NPCs that each plugin has or asked for.
    npcs: std::collections::BTreeSet<NpcKey>,
    /// The entities that each plugin has or asked for, with their types.
    entities: BTreeMap<EntityKey, String>,
    data: plugin_data::Waiting,
    /// The sound calls of this tick: by plugin copy and player.
    sounds: BTreeMap<(String, String, u64, EntityId), u32>,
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
    folders: settings::Folders,
    /// The chunks that plugins read, published by the kernel.
    chunks: RwLock<blocks::Snapshot>,
    /// The chunks that `fetch` brought, for the reads of one tick.
    fetched: RwLock<blocks::Snapshot>,
    /// The block states, for the names that plugins use.
    registry: RwLock<Option<std::sync::Arc<orewyn_shared::world::BlockRegistry>>>,
    /// The loot tables that plugins edit and roll.
    loot: RwLock<Option<std::sync::Arc<dyn orewyn_shared::world::loot::LootBook>>>,
    /// The advancements and statistics that plugins reach.
    progress: advancements::Progress,
    /// The facts of blocks and items that `host:registry` answers with.
    facts: RwLock<Option<std::sync::Arc<dyn orewyn_shared::world::facts::Facts>>>,
    /// The templates and generators that temporary worlds can name.
    catalog: RwLock<Catalog>,
    /// The operator level that each named permission needs.
    permissions: RwLock<BTreeMap<String, u8>>,
    /// The time of day of each world.
    day_times: RwLock<BTreeMap<String, u64>>,
    /// The other settings of each world, published by the kernel.
    states: RwLock<BTreeMap<String, WorldState>>,
    /// What can search each world for structures.
    searchable: RwLock<BTreeMap<String, Searchable>>,
    /// The physics of each world that has one.
    physics: RwLock<collide::Physics>,
    /// Which worlds storage is written for, and the exports.
    storage: Mutex<storage::Storage>,
    /// What the instance knows about items, and how containers are stored.
    items: RwLock<std::sync::Arc<crate::model::item::ItemData>>,
    /// What each player carries, as of the start of this tick.
    carried: RwLock<inventory::Snapshot>,
    /// The paths that plugins wait for.
    paths: Mutex<paths::PathBooks>,
    /// The mobs that plugins ask about.
    senses: Mutex<sensors::SenseBooks>,
    /// What rays can hit.
    targets: rays::Targets,
    /// What plugins run later.
    timers: Mutex<timers::TimerBooks>,
    /// The chunks that plugins keep loaded.
    tickets: Mutex<chunk_tickets::TicketBooks>,
    /// What plugins read of their entities, published by the kernel.
    entity_views: RwLock<BTreeMap<EntityKey, EntityView>>,
    /// Where the values that plugins store on players are read from.
    player_data: RwLock<plugin_data::Players>,
    /// The values that plugins store on each world.
    values: RwLock<world_data::WorldValues>,
    /// The named texts that plugins set for players.
    placeholders: RwLock<placeholders::Placeholders>,
}

pub(super) fn lock_err() -> String {
    "the world service is unavailable".to_owned()
}

impl Worlds {
    /// Gives the loot tables that `host:loot` answers with.
    pub fn set_loot_book(&self, book: std::sync::Arc<dyn orewyn_shared::world::loot::LootBook>) {
        if let Ok(mut loot) = self.loot.write() {
            *loot = Some(book);
        }
    }

    /// The loot tables, when this instance has them.
    #[must_use]
    pub fn loot_book(&self) -> Option<std::sync::Arc<dyn orewyn_shared::world::loot::LootBook>> {
        self.loot.read().ok().and_then(|l| l.clone())
    }

    /// An empty directory.
    #[must_use]
    pub fn new(handles: SharedHandles, default: String, limits: WorldLimits) -> Self {
        Self {
            handles,
            default,
            limits,
            dir: RwLock::default(),
            queue: Mutex::default(),
            folders: settings::Folders::default(),
            chunks: RwLock::default(),
            fetched: RwLock::default(),
            registry: RwLock::default(),
            loot: RwLock::default(),
            progress: advancements::Progress::default(),
            facts: RwLock::default(),
            catalog: RwLock::default(),
            items: RwLock::default(),
            carried: RwLock::default(),
            entity_views: RwLock::default(),
            values: RwLock::default(),
            placeholders: RwLock::default(),
            player_data: RwLock::default(),
            searchable: RwLock::default(),
            physics: RwLock::default(),
            paths: Mutex::default(),
            senses: Mutex::default(),
            targets: rays::Targets::default(),
            timers: Mutex::default(),
            tickets: Mutex::default(),
            permissions: RwLock::default(),
            day_times: RwLock::default(),
            states: RwLock::default(),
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
}

mod advancements;
mod blocks;
mod chunk_tickets;
mod clients;
mod collide;
mod copies;
mod entities;
mod http;
mod npcs;
mod op;
mod paths;
mod rays;
mod sensors;
mod timers;
pub use copies::{Catalog, check_template_path};
pub use op::{FakeChange, FakeRequest, Fetch, Op};
pub(crate) use rays::Target;
pub use saved::{NewWorld, SavedOp};
pub(crate) use sensors::SenseBatch;
mod fetch;
mod inventory;
mod jobs;
mod limits;
pub use limits::WorldLimits;
mod offers;
mod permissions;
mod placeholders;
mod plugin_data;
mod plugin_entities;
mod world_data;
pub use plugin_data::{DataOwner, DataWrite, PlayerWrite};
pub use plugin_entities::{EntityChange, EntityKey, EntityView, MAX_PLUGIN_ENTITIES};
pub use world_data::WorldWrite;
mod reads;
mod settings;
pub use settings::{Edited, FolderWrite, PluginFolder};
mod scene;
mod sender;
mod sounds;
mod structures;
pub use clients::{ClientOp, ClientRow, Shared, SoundSource};
pub use collide::BoxMove;
pub use jobs::Job;
pub use npcs::{NpcChange, NpcGesture, NpcKey};
pub use scene::Scene;
pub use sounds::{MAX_SOUNDS_PER_TICK, SoundOrigin};
pub use structures::Searchable;
mod kernel_side;
pub(crate) use kernel_side::sort_bus;
mod hidden;
mod requests;
mod saved;
mod storage;
mod tab;
pub use hidden::{HiddenChange, HiddenSubject, Hide, Look, Sight};
pub use sender::{Sender, Sent};
pub use storage::{ExportRequest, MAX_STORED_CHUNKS};
pub use tab::TabChange;
mod world_settings;
pub use world_settings::{Setting, WeatherKind, WorldState};
