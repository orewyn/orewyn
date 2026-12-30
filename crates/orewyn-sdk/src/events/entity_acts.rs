//! What players, projectiles and the world do to entities: `orewyn:player/leash-entity`,
//! `unleash-entity`, `shear-entity`, `fish`, `shoot`, `edit-stand`, `break-hanging`,
//! `orewyn:world/projectile-hit`: a projectile is about to hit. A cancel takes away the effects of
//! the hit. The projectile then flies through an entity. On a block, an arrow or a trident sticks
//! and does nothing to the block. Every other projectile is gone.

mod convert;
mod decisions;

use alloc::string::String;
use alloc::vec::Vec;

use super::{BlockDrop, BlockFace, HitTarget, TargetEntity};
use crate::BlockPos;
use crate::handles::PlayerHandle;
pub use crate::world::orewyn::player::events::{BreakCause, BreakLoss, FishState, StandAction};
pub(super) use convert::{
    break_entity, break_hanging, edit_stand, fish, leash, place_hanging, projectile_hit, shear,
    shoot, unleash,
};

/// `orewyn:player/leash-entity`: a player is about to tie a lead to an entity, or to move it.
/// A leash can move to a fence, a mob, a boat or back. A cancel leaves it as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerLeashEntity {
    /// The player.
    pub player: PlayerHandle,
    /// What the lead is on.
    pub target: TargetEntity,
    /// The fence that the leash goes to.
    pub fence: Option<BlockPos>,
    /// The mob or boat that the leash goes to. Without it and `fence`, the player takes it.
    pub holder: Option<TargetEntity>,
}

/// `orewyn:player/unleash-entity`: a player is about to take a lead off an entity, by hand,
/// with shears or by breaking the knot that holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerUnleashEntity {
    /// The player.
    pub player: PlayerHandle,
    /// What loses the lead.
    pub target: TargetEntity,
}

/// `orewyn:player/shear-entity`: a player is about to shear an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerShearEntity {
    /// The player.
    pub player: PlayerHandle,
    /// What is shorn.
    pub target: TargetEntity,
    /// What comes off it.
    pub drops: Vec<BlockDrop>,
}

/// `orewyn:player/fish`: a line is about to be cast, to get a bite, to be reeled in or to lose
/// its bite.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerFish {
    /// The player.
    pub player: PlayerHandle,
    /// What happens with the line.
    pub state: FishState,
    /// What a reel brings up. Empty in every other state.
    pub catch: Vec<BlockDrop>,
    /// The experience points of the catch.
    pub experience: u32,
    /// What the line hangs on as it is reeled in.
    pub hooked: Option<HitTarget>,
}

/// `orewyn:player/shoot`: a player is about to shoot a bow, a crossbow or a trident, or to
/// throw an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerShoot {
    /// The player.
    pub player: PlayerHandle,
    /// The ID of the weapon or the thrown item.
    pub item: String,
    /// The entity type that leaves, without `minecraft:`, such as `arrow`.
    pub projectile: String,
    /// Its speed in thousandths of a block per tick. A full bow shoots at 3000.
    pub speed: u32,
}

/// What a projectile is about to hit.
// closed: a projectile hits an entity or a block, and there is nothing else to hit.
#[derive(Debug, Clone, PartialEq)]
pub enum Impact {
    /// A player or an entity.
    Entity(HitTarget),
    /// A block, on one of its sides.
    Block {
        /// The block.
        block: BlockPos,
        /// The side.
        face: BlockFace,
    },
}

/// `orewyn:world/projectile-hit`: a projectile is about to hit. A cancel takes away the effects of
/// the hit. The projectile then flies through an entity. On a block, an arrow or a trident sticks
/// and does nothing to the block. Every other projectile is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileHit {
    /// What flies.
    pub projectile: TargetEntity,
    /// The player who shot it, if a player did and is here.
    pub shooter: Option<PlayerHandle>,
    /// What it meets.
    pub impact: Impact,
}

/// `orewyn:player/edit-stand`: a player is about to change an armour stand or an item frame. The
/// player puts an item on it, takes one, or turns the item of a frame.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerEditStand {
    /// The player.
    pub player: PlayerHandle,
    /// The stand or the frame.
    pub target: TargetEntity,
    /// What happens to the item.
    pub action: StandAction,
    /// The item's ID.
    pub item: String,
}

/// `orewyn:player/break-hanging`: a player is about to break an item frame, a painting or an
/// armour stand.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerBreakHanging {
    /// The player.
    pub player: PlayerHandle,
    /// The frame, the painting or the stand.
    pub target: TargetEntity,
}

/// `orewyn:world/break-entity`: something is about to break with no act of a player at it. A
/// cancel keeps it.
///
/// It asks about an item frame, a painting or an armour stand that no online player harms. One
/// that lost its support is asked about again 100 ticks later. It also asks about a boat, a
/// minecart or an end crystal that an explosion would harm, whoever caused it.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakEntity {
    /// The entity.
    pub target: TargetEntity,
    /// What breaks it.
    pub cause: BreakCause,
    /// `Item` when a shot only knocks the item out of a frame, else `All`.
    pub loss: BreakLoss,
    /// The online player who caused the explosion of a boat, a minecart or a crystal, if one
    /// did.
    pub player: Option<PlayerHandle>,
}

/// `orewyn:player/place-hanging`: a player is about to hang an item frame or a painting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPlaceHanging {
    /// The player.
    pub player: PlayerHandle,
    /// The held item's ID.
    pub item: String,
    /// The block that it takes.
    pub block: BlockPos,
    /// The side that it faces.
    pub face: BlockFace,
}
