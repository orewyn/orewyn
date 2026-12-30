//! What the events of acts on entities and of projectiles carry.

use orewyn_shared::world::behaviour::Pos;

use super::target_call::{HitTarget, TargetEntity};
use orewyn_contracts::contracts::Handle;

/// How far a player's fishing has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishState {
    /// The line is about to be cast.
    Cast,
    /// A fish is about to bite.
    Bite,
    /// The player reels the line in.
    ReelIn,
    /// The fish is about to get away.
    Miss,
}

/// What happens to the item of an armour stand or a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandAction {
    /// The player puts it there.
    Put,
    /// The player takes it.
    Take,
    /// The player turns it in its frame.
    Turn,
}

/// What a projectile is about to hit.
#[derive(Debug, Clone, PartialEq)]
pub enum Impact {
    /// A player or an entity.
    Entity(HitTarget),
    /// A block, on one of its sides.
    Block {
        /// The block.
        pos: Pos,
        /// The side, 0 (down) to 5 (east).
        face: u8,
    },
}

/// Why an entity is about to break with no act of a player at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakCause {
    /// A blast reaches it.
    Explosion,
    /// A shot of a mob, a dispenser or an absent player meets it.
    Projectile,
    /// Nothing holds it, or a block is in its box.
    Support,
}

/// What breaking it would take away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakLoss {
    /// The entity, with what it holds.
    All,
    /// Only the item in a frame.
    Item,
}

/// What a player, a projectile or the world is about to do.
#[derive(Debug, Clone, PartialEq)]
pub enum EntityAct {
    /// `orewyn:player/leash-entity`.
    Leash {
        /// Who ties it.
        player: Handle,
        /// What gets the lead.
        target: TargetEntity,
        /// The fence that holds it then.
        fence: Option<Pos>,
        /// The mob or boat that holds it then. Without this and `fence`, the player does.
        holder: Option<TargetEntity>,
    },
    /// `orewyn:player/unleash-entity`.
    Unleash {
        /// Who takes it off.
        player: Handle,
        /// What loses the lead.
        target: TargetEntity,
    },
    /// `orewyn:player/shear-entity`.
    Shear {
        /// Who shears.
        player: Handle,
        /// What is shorn.
        target: TargetEntity,
        /// Each item that comes off and how many.
        drops: Vec<(String, u32)>,
    },
    /// `orewyn:player/fish`.
    Fish {
        /// Who fishes.
        player: Handle,
        /// What happens with the line.
        state: FishState,
        /// Each item that a reel brings up and how many.
        catch: Vec<(String, u32)>,
        /// The experience points of the catch.
        experience: u32,
        /// What the line hangs on as it is reeled in.
        hooked: Option<HitTarget>,
    },
    /// `orewyn:player/shoot`.
    Shoot {
        /// Who shoots.
        player: Handle,
        /// The ID of the weapon or thrown item.
        item: String,
        /// The entity type that leaves.
        projectile: String,
        /// Thousandths of a block per tick.
        speed: u32,
    },
    /// `orewyn:world/projectile-hit`.
    ProjectileHit {
        /// What flies.
        projectile: TargetEntity,
        /// Who shot it.
        shooter: Option<Handle>,
        /// What it meets.
        impact: Impact,
    },
    /// `orewyn:player/edit-stand`.
    EditStand {
        /// Who changes it.
        player: Handle,
        /// The stand or the frame.
        target: TargetEntity,
        /// What happens to the item.
        action: StandAction,
        /// The item's ID.
        item: String,
    },
    /// `orewyn:player/break-hanging`.
    BreakHanging {
        /// Who breaks it.
        player: Handle,
        /// The frame or the painting.
        target: TargetEntity,
    },
    /// `orewyn:player/place-hanging`.
    PlaceHanging {
        /// Who hangs it.
        player: Handle,
        /// The held item's ID.
        item: String,
        /// The block that it takes.
        block: Pos,
        /// The side that it faces.
        face: u8,
    },
    /// `orewyn:world/break-entity`.
    BreakEntity {
        /// The frame, painting, boat, minecart or end crystal.
        target: TargetEntity,
        /// What breaks it.
        cause: BreakCause,
        /// What it would lose.
        loss: BreakLoss,
        /// The online player who caused the explosion, if one did.
        player: Option<Handle>,
    },
}

impl EntityAct {
    /// The event that asks about this.
    pub(crate) const fn event(&self) -> &'static str {
        match self {
            Self::Leash { .. } => LEASH,
            Self::Unleash { .. } => UNLEASH,
            Self::Shear { .. } => SHEAR,
            Self::Fish { .. } => FISH,
            Self::Shoot { .. } => SHOOT,
            Self::ProjectileHit { .. } => PROJECTILE_HIT,
            Self::EditStand { .. } => EDIT_STAND,
            Self::BreakHanging { .. } => BREAK_HANGING,
            Self::PlaceHanging { .. } => PLACE_HANGING,
            Self::BreakEntity { .. } => BREAK_ENTITY,
        }
    }
}

pub(crate) const LEASH: &str = "orewyn:player/leash-entity";
pub(crate) const UNLEASH: &str = "orewyn:player/unleash-entity";
pub(crate) const SHEAR: &str = "orewyn:player/shear-entity";
pub(crate) const FISH: &str = "orewyn:player/fish";
pub(crate) const SHOOT: &str = "orewyn:player/shoot";
pub(crate) const PROJECTILE_HIT: &str = "orewyn:world/projectile-hit";
pub(crate) const EDIT_STAND: &str = "orewyn:player/edit-stand";
pub(crate) const BREAK_HANGING: &str = "orewyn:player/break-hanging";
pub(crate) const PLACE_HANGING: &str = "orewyn:player/place-hanging";
pub(crate) const BREAK_ENTITY: &str = "orewyn:world/break-entity";

/// What one of these events carries.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityActCall {
    /// What is about to happen.
    pub act: EntityAct,
    /// Which of the things that the kernel holds back this is.
    pub(crate) ticket: u64,
}

/// The positions in it are finite.
impl Eq for EntityActCall {}
