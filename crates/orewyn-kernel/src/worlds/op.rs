//! The changes that plugins ask for.

use crate::kernel::{chunks::CopyRequest, store::EntityId, worlds::ClientOp};
use crate::model::{GameMode, PlayerCommand, WorldInfo, item::InventoryOp, item::SlotWrite};
mod fakes;
mod fetch;
pub use fakes::{FakeChange, FakeRequest};
pub use fetch::{Fetch, FindPoints, NearestPoint, PointHold, PointSearch, PointsOp};
/// A change that a plugin asked for, applied after the plugin calls of a tick, in order.
#[derive(Debug)]
pub enum Op {
    /// A sound at a place of a world, for every player near, from `host:display/write`.
    WorldSound {
        /// The world.
        world: String,
        /// The place.
        at: [f64; 3],
        /// What plays.
        sound: crate::model::NamedSound,
        /// The player who does not hear it, as their client has played it.
        except: Option<EntityId>,
    },
    /// A change of the scoreboard of the instance, from `host:scoreboard/write`.
    Scoreboard(Box<crate::model::scoreboard::ScoreChange>),
    /// A change of the operators, the bans or the whitelist, from `host:access/write`.
    Access(Box<crate::model::ManagementCall>),
    /// The ticks, backups, pregeneration or the profiler.
    Instance(crate::kernel::ticking::InstanceOp),
    /// The completions that a plugin has for an argument of its command.
    Suggest {
        /// The plugin that answers.
        plugin: String,
        /// The number of the request.
        ticket: u32,
        /// One completion a line.
        words: String,
    },
    /// What a plugin says to a command of standard input or RCON.
    Console {
        /// Who says it.
        plugin: String,
        /// The number of the command.
        console: u32,
        /// Its text or result.
        said: crate::kernel::commands::Said,
    },
    /// What a command of a plugin changed.
    CommandSuccess(Box<crate::kernel::commands::Success>),
    /// A command line that a plugin runs.
    Run(Box<crate::kernel::commands::Asked>),
    /// What a plugin asks of the tests, from `host:tests/run`.
    Test(crate::kernel::testing::TestAsk),
    /// A change of an NPC, from `host:npcs/write`.
    NpcChange {
        /// Which.
        key: super::NpcKey,
        /// What happens to it.
        change: super::NpcChange,
    },
    /// A change of an entity that a plugin spawns, from `host:entities/write`.
    PluginEntity {
        /// Which.
        key: super::EntityKey,
        /// What happens to it.
        change: super::EntityChange,
    },
    /// A new temporary world.
    Create {
        /// Its ID and spawn point.
        info: WorldInfo,
        /// What its chunks are made of.
        from: CopyRequest,
    },
    /// A change of the saved worlds, from `host:saved-worlds/manage` or `host:saved-worlds/delete`.
    Saved(super::SavedOp),
    /// A setting of a world, from `host:worlds/manage`.
    Setting {
        /// The world ID.
        world: String,
        /// The setting.
        setting: super::Setting,
    },
    /// The game mode of new players, from `host:worlds/manage`.
    DefaultGameMode(GameMode),
    /// Blocks to set, from `host:blocks/write`: positions with states, and neighbour updates.
    SetBlocks(String, Vec<([i32; 3], u32)>, bool),
    /// Biomes to set, from `host:blocks/write`: the world, positions with biome IDs.
    SetBiomes(String, Vec<([i32; 3], u32)>),
    /// Something to cause in a world, from `host:blocks/write`: the world and what.
    Cause(String, crate::kernel::Deed),
    /// Block entities to set, from `host:blocks/write`: the world, positions with NBT.
    SetBlockEntities(String, Vec<([i32; 3], Vec<u8>)>),
    /// Saved entities to place, from `host:entities/write.restore`.
    RestoreEntities {
        /// The world ID.
        world: String,
        /// The block that their positions count from.
        at: [i32; 3],
        /// The entities.
        entities: Vec<crate::model::StructureEntity>,
    },
    /// Entities to remove, from `host:entities/write.remove-restored`: the world and the mark.
    RemoveRestored(String, String),
    /// A change of what a player carries, from `host:inventory/write`.
    Inventory(EntityId, InventoryOp),
    /// A read or a change of one slot of an entity, from `host:inventory`.
    ItemSlots(Box<crate::kernel::item_slots::SlotsCall>),
    /// A change of a container, from `host:inventory/write`.
    Container {
        /// The world ID.
        world: String,
        /// The block that was named.
        pos: [i32; 3],
        /// The slots to set; `None` empties every slot.
        slots: Option<Vec<SlotWrite>>,
    },
    /// A fill of a container with loot, from `host:loot/tables`.
    FillLoot(Box<crate::kernel::inventory::Fill>),
    /// A copy to wake in the next tick: the plugin of the copy.
    Wake(String),
    /// Chunks to bring to the reads, from `host:blocks/read.fetch`.
    Fetch(Fetch),
    /// A search, a claim or a release of points of interest.
    Points(PointsOp),
    /// A call of `host:nbt`.
    Nbt(Box<crate::kernel::nbt_data::NbtCall>),
    /// Put a copy back to its template.
    Reset {
        /// The world ID.
        world: String,
    },
    /// Save a copy as a new template.
    SaveTemplate {
        /// The world ID.
        world: String,
        /// The new template ID.
        id: String,
        /// Its folder.
        path: String,
    },
    /// Save the changed chunks of a world now.
    SaveWorld {
        /// The world ID.
        world: String,
    },
    /// Load stored chunks for the write that follows.
    LoadStored {
        /// The world ID.
        world: String,
        /// The chunks.
        chunks: Vec<orewyn_shared::world::ChunkPos>,
    },
    /// Write a world in another format.
    Export {
        /// The world ID.
        world: String,
        /// What to write.
        request: super::ExportRequest,
    },
    /// Keep a chunk loaded, or let it go.
    ChunkTicket(super::ChunkAsk),
    /// End the temporary world with this ID.
    Unload(String),
    /// Move a player.
    Move {
        /// The player.
        entity: EntityId,
        /// The world ID.
        world: String,
        /// Where in it; `None` for the spawn point.
        at: Option<[f64; 3]>,
    },
    /// A system message or a line of chat for a player.
    Tell {
        /// Who reads it; `None` for every player.
        entity: Option<EntityId>,
        /// What they read.
        command: Box<PlayerCommand>,
    },
    /// A value to store on a chunk or a block, from `host:data/write`.
    Data(super::DataWrite),
    /// Sets or removes one value that a plugin stores on a world.
    WorldData(super::WorldWrite),
    /// Sets or removes one value that a plugin stores on an entity.
    EntityData(super::EntityWrite),
    /// A value to store on a player, from `host:data/write`.
    PlayerData(super::PlayerWrite),
    /// A change of an entity that is no player, falling block or NPC.
    Entity(crate::kernel::entities::EntityOp),
    /// A change of one player's fake blocks, from `host:display/write`.
    Fake(FakeRequest),
    /// A change of the tab list, from `host:display/write`.
    Tab {
        /// The plugin that asked.
        plugin: String,
        /// The change.
        change: super::TabChange,
    },
    /// A change of a map, from `host:maps/write`.
    Map(crate::kernel::maps::MapAsk),
    Nickname(super::tab::NicknameAsk),
    /// A change of who sees what.
    Hidden {
        /// The plugin that asks.
        plugin: String,
        /// The change.
        change: super::HiddenChange,
    },
    /// Spawn or change an NPC, or remove it.
    Npc {
        /// Which.
        key: super::NpcKey,
        /// The NPC; `None` removes it.
        npc: Option<crate::model::Npc>,
    },
    /// The links of the pause menu, of a player or of everyone.
    ServerLinks {
        /// The plugin that asks.
        plugin: String,
        /// The player; `None` is everyone.
        player: Option<EntityId>,
        /// The links; `None` takes the plugin's away.
        links: Option<Vec<(String, String)>>,
    },
    /// A change of a plugin's resource pack at a player.
    ResourcePack {
        /// The plugin that asks.
        plugin: String,
        /// The player.
        player: EntityId,
        /// What it asks.
        change: crate::kernel::packs::PackChange,
    },
    /// A placeholder of a player, from `host:placeholders/write`.
    Placeholder {
        /// The plugin that sets it.
        plugin: String,
        /// The player.
        entity: EntityId,
        /// Its name.
        name: String,
        /// The text; `None` removes it.
        value: Option<String>,
    },
    /// A change of a player's client: kick, teleport, game mode, abilities.
    Client {
        /// The player.
        entity: EntityId,
        /// The change.
        op: ClientOp,
    },
}
