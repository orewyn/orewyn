//! What is kept of a player between visits, and where
//! ([ADR-0152](../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).

use serde::{Deserialize, Serialize};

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
    /// The vehicle that left with the player, as vanilla's `RootVehicle`.
    #[serde(default)]
    pub root_vehicle: Option<Box<RootVehicle>>,
}

/// The vehicle of a player who left while riding, with everything else that sat on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootVehicle {
    /// The UUID of what the player sat on: the root vehicle or one of its riders.
    pub attach: [u8; 16],
    /// The root vehicle and its riders, as the network NBT of an entity.
    pub entity: Vec<u8>,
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
