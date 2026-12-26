//! What plugins can ask of worlds: the shared directory of worlds and
//! players and the queue of changes that the kernel applies once a tick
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
    /// The seed of its providers, which seeds the loot rolls of plugins.
    pub seed: i64,
}

#[derive(Debug, Default)]
struct Directory {
    worlds: BTreeMap<String, WorldRow>,
    player_world: BTreeMap<EntityId, String>,
    /// What plugins can read about each player's client.
    player_client: BTreeMap<EntityId, ClientRow>,
}

#[derive(Debug, Default)]
struct Queue {
    ops: Vec<((String, u64), Op)>,
    op_seq: BTreeMap<String, u64>,
    /// Worlds that this tick creates, and whether each is a copy of a template.
    pending: BTreeMap<String, bool>,
    /// The saved worlds that this tick makes.
    saving: std::collections::BTreeSet<String>,
    tickets: BTreeMap<String, u64>,
    /// The jobs of each plugin that have no answer yet.
    jobs: BTreeMap<(String, Job), u32>,
    /// The HTTP requests that wait for a response, by number, with their plugin.
    http: BTreeMap<u64, (String, crate::model::HttpAnswer)>,
    /// The number of the last HTTP request.
    http_last: u64,
    /// The NPCs that each plugin has or asked for.
    npcs: std::collections::BTreeSet<NpcKey>,
    /// The entities that each plugin has or asked for.
    entities: owned::Owned,
    data: plugin_data::Waiting,
    /// The sound calls of this tick: by plugin and player.
    sounds: BTreeMap<(String, EntityId), u32>,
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
    /// The version of each section of `chunks`.
    versions: RwLock<blocks::sections::Versions>,
    /// The chunks that `fetch` brought, for the reads of one tick.
    fetched: RwLock<blocks::Snapshot>,
    /// The block states, for the names that plugins use.
    registry: RwLock<Option<std::sync::Arc<orewyn_shared::world::BlockRegistry>>>,
    /// The loot tables that plugins edit and roll.
    loot: RwLock<Option<std::sync::Arc<dyn orewyn_shared::world::loot::LootBook>>>,
    /// The storage of each world that has one, for `host:old-chunks`.
    old_chunks: old_chunks::Storages,
    /// The advancements and statistics that plugins reach.
    progress: advancements::Progress,
    /// The facts of blocks and items that `host:registry` answers with.
    facts: RwLock<Option<std::sync::Arc<dyn orewyn_shared::world::facts::Facts>>>,
    /// The templates and generators that temporary worlds can name.
    catalog: RwLock<Catalog>,
    /// The operator level that each named permission needs.
    permissions: RwLock<BTreeMap<String, u8>>,
    /// The critical plugins, each with what makes it so.
    critical: critical::Critical,
    /// The day clock and the dimension type of each world.
    clocks: RwLock<BTreeMap<String, world_settings::WorldClock>>,
    /// The other settings of each world, published by the kernel.
    states: RwLock<BTreeMap<String, WorldState>>,
    /// What can search each world for structures.
    searchable: RwLock<BTreeMap<String, Searchable>>,
    /// The names of the biomes, by their IDs in the biome registry.
    biomes: std::sync::OnceLock<std::sync::Arc<[String]>>,
    /// The physics of each world that has one.
    physics: RwLock<collide::Physics>,
    /// Which worlds storage is written for, and the exports.
    storage: Mutex<storage::Storage>,
    /// What the instance knows about items, and how containers are stored.
    items: RwLock<std::sync::Arc<crate::model::item::ItemData>>,
    /// What each player carries, as of the start of this tick.
    carried: RwLock<inventory::Snapshot>,
    /// What lies in the open slots of the plugin menus that players have open.
    menus: RwLock<inventory::Menus>,
    /// The paths that plugins wait for.
    paths: Mutex<paths::PathBooks>,
    /// The mobs that plugins ask about.
    senses: Mutex<sensors::SenseBooks>,
    /// What rays can hit.
    targets: rays::Targets,
    /// The placed entities and carts that plugins read.
    placed: placed::Placements,
    /// What plugins run later.
    timers: Mutex<timers::TimerBooks>,
    /// The chunks that plugins keep loaded.
    tickets: Mutex<chunk_tickets::TicketBooks>,
    /// What plugins read of their entities, published by the kernel.
    entity_views: RwLock<EntityViews>,
    /// What plugins read of entities that they name by UUID.
    named: plugin_data::NamedEntities,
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
mod critical;
mod entities;
mod http;
mod new;
mod npcs;
mod old_chunks;
mod op;
mod paths;
mod rays;
mod sensors;
mod timers;
pub use copies::{Catalog, check_template_path};
pub use op::{FakeChange, FakeRequest, Fetch, Op};
pub(crate) use placed::Seen;
pub(crate) use rays::{Crowd, Target};
pub use saved::{NewWorld, SavedOp};
pub(crate) use sensors::SenseBatch;
mod fetch;
mod inventory;
mod jobs;
mod limits;
pub use limits::WorldLimits;
mod entity_reads;
mod offers;
mod owned;
mod permissions;
mod placed;
mod placeholders;
mod plugin_data;
mod plugin_entities;
mod world_data;
pub(crate) use plugin_data::NamedValues;
pub use plugin_data::{DataOwner, DataWrite, EntityTarget, EntityWrite, PlayerWrite};
pub(crate) use plugin_entities::EntityViews;
pub use plugin_entities::{EntityChange, EntityKey, EntityView};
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
mod hidden;
mod kernel_side;
mod requests;
mod saved;
mod storage;
mod tab;
pub use hidden::{HiddenChange, HiddenSubject, Hide, Look, Sight};
pub use sender::Sender;
pub use storage::{ExportRequest, MAX_STORED_CHUNKS};
pub use tab::TabChange;
mod world_settings;
pub use world_settings::{Setting, WeatherKind, WorldState};
