//! What is kept of a player between visits, and where
//! ([ADR-0152](../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::EffectInstance;
use crate::model::client::GameMode;
use crate::model::experience::Experience;
use crate::model::item::{ItemStack, RecipeBook};
use crate::model::statistics::Statistics;
use crate::model::waypoint::WaypointIcon;

/// The entities on the left and the right shoulder of a player, each as the network NBT of an
/// entity.
pub type Shoulders = [Option<Vec<u8>>; 2];

/// A player as it was when it left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SavedPlayer {
    /// The world ID.
    pub dimension: String,
    /// `[x, y, z]`, finite.
    pub position: [f64; 3],
    /// `[yaw, pitch]`, finite.
    pub rotation: [f32; 2],
    /// The game mode.
    pub mode: GameMode,
    /// Whether the player flew.
    pub flying: bool,
    /// What the player carried.
    pub items: SavedItems,
    /// The hit points of the player.
    #[serde(default = "full_health")]
    pub health: f32,
    /// The experience of the player.
    #[serde(default)]
    pub experience: Experience,
    /// The hunger of the player.
    #[serde(default)]
    pub food: SavedFood,
    /// The recipe book of the player.
    #[serde(default)]
    pub recipes: RecipeBook,
    /// What the player has done, counted.
    #[serde(default)]
    pub statistics: Statistics,
    /// How the player's waypoint is drawn.
    #[serde(default)]
    pub waypoint: WaypointIcon,
    /// The active status effects.
    #[serde(default)]
    pub effects: Vec<EffectInstance>,
    /// The yellow hearts.
    #[serde(default)]
    pub absorption: f32,
    /// The fire, air and cold of the player.
    #[serde(default)]
    pub exposure: SavedExposure,
    /// The entities on the left and the right shoulder.
    #[serde(default)]
    pub shoulders: Shoulders,
    /// The player's tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The post effects on its screen, in the order they were added.
    #[serde(default)]
    pub post_effects: Vec<String>,
    /// The player's own respawn point.
    #[serde(default)]
    pub respawn: Option<Box<RespawnPoint>>,
    /// Where the player last died, where a recovery compass points.
    #[serde(default)]
    pub last_death: Option<Box<BlockPlace>>,
    /// The attributes that plugins changed.
    #[serde(default)]
    pub attributes: Vec<super::SavedAttribute>,
}

/// A block of a world, as vanilla's `GlobalPos`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPlace {
    /// The world ID.
    pub dimension: String,
    /// `[x, y, z]`.
    pub pos: [i32; 3],
}

/// The health of a player that nothing has hurt.
#[must_use]
pub const fn full_health() -> f32 {
    20.0
}

/// Where a player respawns instead of at the world's spawn point: a bed or a respawn anchor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RespawnPoint {
    /// The world ID.
    pub dimension: String,
    /// The head of the bed, or the anchor.
    pub pos: [i32; 3],
    /// Where the player looks when it respawns.
    pub yaw: f32,
    /// How far up or down the player then looks.
    #[serde(default)]
    pub pitch: f32,
    /// Holds even without its block.
    pub forced: bool,
}

/// The hunger of a player, under vanilla's names.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SavedFood {
    /// Food points, 0 to 20.
    pub level: u32,
    /// Saturation.
    pub saturation: f32,
    /// Exhaustion.
    pub exhaustion: f32,
    /// Ticks towards the next heal or starvation.
    pub timer: u32,
}

impl Default for SavedFood {
    fn default() -> Self {
        Self {
            level: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            timer: 0,
        }
    }
}

/// The fire, air and cold of a player, in ticks, as vanilla's `Fire`, `Air` and
/// `TicksFrozen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedExposure {
    /// Air left.
    pub air: i32,
    /// Ticks left on fire; negative while fire has not caught yet.
    pub fire: i32,
    /// Ticks of cold taken up.
    pub frozen: i32,
}

impl Default for SavedExposure {
    fn default() -> Self {
        Self {
            air: 300,
            fire: -20,
            frozen: 0,
        }
    }
}

/// The items of a player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SavedItems {
    /// The inventory, by the slot of the player's window: 5 to 8 are armour, 9 to 35 the
    /// main part, 36 to 44 the hotbar and 45 the off hand.
    pub inventory: Vec<(u8, ItemStack)>,
    /// The ender chest, by slot.
    pub ender: Vec<(u8, ItemStack)>,
    /// The selected hotbar slot, 0 to 8.
    pub selected: u8,
}

// A store gives finite values only, so equality is total.
impl Eq for SavedPlayer {}

/// Where player data is kept.
pub trait PlayerStore: Send + Sync {
    /// The saved player, or `None` for one who is new.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String>;

    /// The counters of a player that [`PlayerStore::load`] does not give, so that
    /// a player without player data keeps them. Empty when there are none.
    fn statistics(&self, uuid: Uuid) -> Statistics;

    /// Keeps a player.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String>;

    /// The kernel has let go of a player who left, after its last writes. A
    /// store that other instances share gives the player up here.
    fn left(&self, _uuid: Uuid) {}

    /// The values that plugins stored on a player, as `orewyn_shared::world::plugin_data`
    /// writes them; `None` when nothing was ever kept of the player.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String>;

    /// Keeps the values of a player who has data; empty removes them.
    ///
    /// # Errors
    ///
    /// The data cannot be written, or there is none of the player.
    fn set_plugin_data(&self, uuid: Uuid, data: &[u8]) -> Result<(), String>;

    /// The compound that keeping `player` would write, as network NBT: what Orewyn writes
    /// over every other key of the stored data.
    ///
    /// # Errors
    ///
    /// The stored data cannot be read, or the store keeps none.
    fn nbt(&self, _uuid: Uuid, _player: &SavedPlayer) -> Result<Vec<u8>, String> {
        Err("this store keeps no player data".to_owned())
    }

    /// The player that the compound of a player holds.
    ///
    /// # Errors
    ///
    /// No player can be read from it.
    fn read_nbt(&self, _uuid: Uuid, _nbt: &[u8]) -> Result<SavedPlayer, String> {
        Err("this store keeps no player data".to_owned())
    }

    /// Keeps the whole compound of a player and answers what it holds.
    ///
    /// # Errors
    ///
    /// The data cannot be written, or a player cannot be read from it.
    fn set_nbt(&self, _uuid: Uuid, _nbt: &[u8]) -> Result<SavedPlayer, String> {
        Err("this store keeps no player data".to_owned())
    }
}
