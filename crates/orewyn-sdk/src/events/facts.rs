//! What a player did, told after it happened, whether or not `vanilla:statistics` counts it.
//! React to these events: nothing waits for an answer.

use crate::handles::PlayerHandle;
use alloc::string::String;

/// What killed a player.
// closed: whatever kills is nothing alive, a mob or a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Killer {
    /// Nothing that lives, such as lava.
    None,
    /// A mob, by the ID of its type.
    Mob(String),
    /// Another player, or the player itself.
    Player(PlayerHandle),
}

/// `orewyn:player/used`: a player used an item and it did something: what vanilla counts as
/// used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerUsed {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bow`.
    pub item: String,
}

/// `orewyn:player/crafted`: a player took what a crafting slot, a station or a furnace made, a
/// shift click included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCrafted {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bow`.
    pub item: String,
    /// How many it took.
    pub count: u32,
}

/// `orewyn:player/used-recipe`: a player took what a recipe of the recipe book made, from a
/// crafting grid or a furnace. One take from a furnace raises it for each recipe that the
/// furnace counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerUsedRecipe {
    /// The player.
    pub player: PlayerHandle,
    /// The recipe, such as `minecraft:oak_planks`.
    pub recipe: String,
}

/// `orewyn:player/dropped`: a stack left a player as a drop: thrown, lost at death, or thrown
/// out of a screen or a full inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDropped {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bow`.
    pub item: String,
    /// How many left.
    pub count: u32,
}

/// `orewyn:player/picked-up`: a stack that lay in the world went into a player's inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPickedUp {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bow`.
    pub item: String,
    /// How many the stack held, also when only a part fit.
    pub count: u32,
}

/// `orewyn:player/mined`: a player broke a block in survival and it dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMined {
    /// The player.
    pub player: PlayerHandle,
    /// The block's ID.
    pub block: String,
}

/// `orewyn:player/broke`: a player's tool or armour broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerBroke {
    /// The player.
    pub player: PlayerHandle,
    /// The item's ID, such as `minecraft:bow`.
    pub item: String,
}

/// `orewyn:player/interacted`: a player did something with a block or an entity that vanilla
/// counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInteracted {
    /// The player.
    pub player: PlayerHandle,
    /// Vanilla's statistic of it without `minecraft:`, such as `open_chest`, `pot_flower` or
    /// `animals_bred`.
    pub act: String,
}

/// `orewyn:player/fell`: a player landed after a fall.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerFell {
    /// The player.
    pub player: PlayerHandle,
    /// The distance, as the block landed on counts it.
    pub blocks: f64,
}

/// `orewyn:player/hurt`: a blow cost a player health or was held back. Each value is in health
/// points.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerHurt {
    /// The player.
    pub player: PlayerHandle,
    /// What a shield blocked.
    pub blocked: f32,
    /// What resistance took off.
    pub resisted: f32,
    /// What absorption took.
    pub absorbed: f32,
    /// What reached the health.
    pub taken: f32,
}

/// `orewyn:player/hit`: a blow of a player cost another player health.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerHit {
    /// The player.
    pub player: PlayerHandle,
    /// The health that it took.
    pub health: f32,
    /// Whether it was a swing or a stab, not a sweep or a shot.
    pub swing: bool,
}

/// `orewyn:player/died`: a player died.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDied {
    /// The player.
    pub player: PlayerHandle,
    /// What killed it.
    pub killer: Killer,
}

/// `orewyn:player/quit`: a player is about to leave the instance. The handle still works, so a
/// write in the handler is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerQuit {
    /// The player.
    pub player: PlayerHandle,
}

/// One of the events that tell what a player did.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Fact {
    /// [`PlayerUsed`].
    PlayerUsed(PlayerUsed),
    /// [`PlayerCrafted`].
    PlayerCrafted(PlayerCrafted),
    /// [`PlayerUsedRecipe`].
    PlayerUsedRecipe(PlayerUsedRecipe),
    /// [`PlayerDropped`].
    PlayerDropped(PlayerDropped),
    /// [`PlayerPickedUp`].
    PlayerPickedUp(PlayerPickedUp),
    /// [`PlayerMined`].
    PlayerMined(PlayerMined),
    /// [`PlayerBroke`].
    PlayerBroke(PlayerBroke),
    /// [`PlayerInteracted`].
    PlayerInteracted(PlayerInteracted),
    /// [`PlayerFell`].
    PlayerFell(PlayerFell),
    /// [`PlayerHurt`].
    PlayerHurt(PlayerHurt),
    /// [`PlayerHit`].
    PlayerHit(PlayerHit),
    /// [`PlayerDied`].
    PlayerDied(PlayerDied),
    /// [`PlayerQuit`].
    PlayerQuit(PlayerQuit),
}
