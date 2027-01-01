//! What plugins can ask of worlds: the shared directory of worlds and players, and the
//! queue of changes that the kernel applies once a tick
//! ([ADR-0031](../../../../docs/adr/ADR-0031-worlds-as-store-partitions.md)).
//!
//! Plugins ask while the kernel takes in what they asked before. A thread that holds several
//! locks of [`Worlds`] takes them in this order, and may skip any of them:
//!
//! 1. the books of paths, or of senses
//! 2. the catalog
//! 3. the directory
//! 4. the queue
//! 5. the books of chunk tickets, of views, or the taken writes (`flight`)
//!
//! The other tables are never held while the queue is taken.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::ChunkPos;

use row::Directory;
pub use row::WorldRow;
use table::{Table, lock_err};

use crate::kernel::{handles::SharedHandles, store::EntityId};
use crate::model::InstanceFacts;

/// The worlds, shared between the kernel thread and the plugin host. The kernel publishes a
/// copy of it, a view, that plugins read while the kernel changes this one (`view`): each
/// [`Table`] is frozen in a view, and each `Arc` is the same in all of them.
#[derive(Debug, Default)]
pub struct Worlds {
    handles: SharedHandles,
    default: String,
    limits: WorldLimits,
    dir: Table<Directory>,
    queue: Arc<Mutex<Queue>>,
    signal: Arc<sent::Signal>,
    /// The folder of each plugin ID.
    folder_files: Table<settings::FolderFiles>,
    /// The keys that plugins add to their folders.
    folders: Arc<settings::Folders>,
    /// What plugins read about the running instance.
    instance: Table<InstanceFacts>,
    /// The chunks that plugins read, published by the kernel.
    chunks: Table<blocks::Snapshot>,
    inhabited: Table<BTreeMap<String, crate::kernel::chunks::Times>>,
    /// The version of each section of `chunks`.
    versions: Table<blocks::sections::Versions>,
    /// The chunks that `fetch` brought, for the reads of one tick.
    fetched: Table<blocks::Snapshot>,
    /// The block states, for the names that plugins use.
    registry: Table<Option<Arc<orewyn_shared::world::BlockRegistry>>>,
    /// The loot tables that plugins edit and roll.
    loot: Table<Option<Arc<dyn orewyn_shared::world::loot::LootBook>>>,
    /// Whether a plugin claims `compost` of the composter.
    composters: Table<bool>,
    /// The command storage, which the tick changes.
    pub(crate) storages: Arc<crate::kernel::nbt_data::SharedStorages>,
    /// The dialogs that plugins show by their ID.
    dialogs: Table<Option<DialogIds>>,
    /// What `host:tests/run` checks a run against.
    tests: Arc<testing::Tests>,
    /// The storage of each world that has one, for `host:old-chunks`.
    old_chunks: Arc<old_chunks::Storages>,
    /// The advancements and statistics that plugins reach.
    progress: Arc<advancements::Progress>,
    /// What a reload of the data packs read, until the tick takes it.
    swap: Arc<Mutex<Option<crate::kernel::Swap>>>,
    /// The facts of blocks and items that `host:registry` answers with.
    facts: Table<Option<Arc<dyn orewyn_shared::world::facts::Facts>>>,
    /// The templates and generators that temporary worlds can name.
    catalog: Table<Catalog>,
    /// The named permissions, with the operator level that each needs.
    permissions: Table<Registry>,
    /// The critical plugins, each with what makes it so.
    critical: Arc<critical::Critical>,
    /// The day clock and the dimension type of each world.
    clocks: Table<BTreeMap<String, world_settings::WorldClock>>,
    /// The operators, the bans and the whitelist, which the instance shares with its logins.
    access: Table<Option<Lists>>,
    /// The other settings of each world, published by the kernel.
    states: Table<BTreeMap<String, WorldState>>,
    /// What can search each world for structures.
    searchable: Table<BTreeMap<String, Searchable>>,
    /// The biomes and the point of interest tags that the instance started with.
    names: Arc<std::sync::OnceLock<reads::Names>>,
    /// The physics of each world that has one.
    physics: Table<collide::Physics>,
    /// Which worlds storage is written for, and the exports.
    storage: Arc<Mutex<storage::Storage>>,
    /// What the instance knows about items, and how containers are stored.
    items: Table<Arc<crate::model::item::ItemData>>,
    /// The maps of the save, when this instance keeps them.
    maps: Table<Option<Arc<crate::kernel::maps::MapShelf>>>,
    /// What each player carries, as of the start of this tick.
    carried: Table<inventory::Snapshot>,
    /// What lies in the open slots of the plugin menus that players have open.
    menus: Table<inventory::Menus>,
    /// The paths that plugins wait for.
    paths: Arc<Mutex<paths::PathBooks>>,
    /// The mobs that plugins ask about.
    senses: Arc<Mutex<sensors::SenseBooks>>,
    ears: Arc<Mutex<vibrations::EarBooks>>,
    /// What rays can hit.
    targets: published::Wanted<BTreeMap<String, Crowd>>,
    placed: published::Wanted<published::Lists<Seen>>,
    mobs: published::Wanted<published::Lists<SeenMob>>,
    loose: published::Wanted<published::Lists<SeenItem>>,
    carts: published::Wanted<published::Lists<SeenCart>>,
    clouds: published::Wanted<published::Lists<SeenCloud>>,
    /// What plugins run later.
    timers: Arc<Mutex<timers::TimerBooks>>,
    /// The chunks that plugins keep loaded.
    tickets: Arc<Mutex<chunk_tickets::TicketBooks>>,
    /// The force loaded chunks of each world, published by the kernel.
    forced: Table<BTreeMap<String, Arc<[ChunkPos]>>>,
    /// What plugins read of their entities, published by the kernel.
    entity_views: Table<EntityViews>,
    /// What plugins read of entities that they name by UUID.
    named: plugin_data::NamedEntities,
    scoreboard: Arc<std::sync::RwLock<crate::model::scoreboard::Scoreboard>>,
    /// Where the values that plugins store on players are read from.
    player_data: Table<plugin_data::Players>,
    /// The values that plugins store on each world.
    values: Table<world_data::WorldValues>,
    /// The named texts that plugins set for players.
    placeholders: Table<placeholders::Placeholders>,
    components: Table<crate::kernel::store::ComponentView>,
    progressed: Table<imbl::OrdMap<EntityId, advancements::Progressed>>,
    /// The stored values that are taken and that the tables do not show yet.
    flight: flight::Layer,
    ticks: published::Wanted<BTreeMap<String, blocks::Waiting>>,
    /// The number of this view; 0 for the worlds that the kernel changes.
    number: u64,
    /// The newest view, the views that plugins keep and who waits for one.
    books: view::Books,
}

impl Worlds {
    /// An empty directory.
    #[must_use]
    pub fn new(handles: SharedHandles, default: String, limits: WorldLimits) -> Self {
        Self {
            handles,
            default,
            limits,
            ..Self::default()
        }
        .with_signal()
    }

    /// The world ID of a world handle.
    fn world_id(&self, world: Handle) -> Result<String, String> {
        let id = self.handles.resolve_world(world);
        id.ok_or_else(|| "not a live world handle".to_owned())
    }
}

mod advancements;
pub(crate) mod blocks;
mod can_build;
mod chunk_tickets;
pub use chunk_tickets::ChunkAsk;
mod clients;
mod collide;
mod copies;
mod critical;
mod dialogs;
mod entities;
mod http;
mod npcs;
mod old_chunks;
mod op;
mod paths;
mod rays;
mod row;
mod scoreboard;
mod sensors;
pub(super) mod table;
mod testing;
mod timers;
pub(crate) mod vibrations;
mod view;
pub use copies::{Catalog, KeptSpawn, check_template_path};
pub use dialogs::DialogIds;
pub use op::*;
pub use published::{Seen, SeenCart, SeenCloud, SeenItem, SeenMob, Spot};
pub(crate) use rays::{Crowd, Target};
pub use saved::{NewWorld, SavedOp};
pub(crate) use sensors::SenseBatch;
mod fetch;
mod flight;
mod queue;
mod sent;
mod share;
use queue::Queue;
pub use sent::Sent;
mod ground;
mod inhabited;
mod inventory;
mod jobs;
mod limits;
mod maps;
pub use limits::WorldLimits;
mod entity_reads;
mod offers;
mod owned;
pub(crate) mod permissions;
pub use permissions::{Declared, Family, Lists, PermissionEntries, PlayerPermissions, Registry};
mod placed;
mod placeholders;
mod plugin_data;
mod plugin_entities;
mod points;
mod published;
mod world_data;
pub use plugin_data::{DataOwner, DataWrite, EntityTarget, EntityWrite, PlayerWrite};
pub(crate) use plugin_data::{NamedAttributes, NamedTags, NamedValues, Seating};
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
pub use clients::{ClientOp, ClientRow, PostEffectChange, Shared, SoundSource};
pub use collide::BoxMove;
pub use jobs::{Awaited, Job};
pub use npcs::{NpcChange, NpcGesture, NpcKey};
pub use scene::Scene;
pub use sounds::{MAX_SOUNDS_PER_TICK, SoundOrigin, WorldSound};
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
pub(crate) use testing::IN_ENVIRONMENT;
pub use view::Reading;
mod world_settings;
pub use world_settings::{Setting, WeatherKind, WorldState};
