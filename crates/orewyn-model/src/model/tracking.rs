//! What a client is told about others: the tab list, and the entities in view
//! ([ADR-0151](../../docs/adr/ADR-0151-player-visibility-and-game-modes.md),
//! [ADR-0239](../../docs/adr/ADR-0239-tracking-in-the-tick.md)).

mod stance;

use std::sync::Arc;

pub use stance::{EffectLook, Stance};

use uuid::Uuid;

use super::combat::Hurt;
use super::waypoint::WaypointChange;
use super::{AttributeState, LeashHolder};

use crate::model::entity::{EntitySpawn, EntityUpdate};
use crate::model::interaction::{Hand, SwingAnimation};
use crate::model::item::ItemStack;

/// A place on a body that others see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EquipmentSlot {
    /// The held item.
    MainHand,
    /// The item in the other hand.
    OffHand,
    /// Boots.
    Feet,
    /// Leggings.
    Legs,
    /// A chestplate or an elytra.
    Chest,
    /// A helmet or whatever else is on the head.
    Head,
    /// The armour or cloth of an animal.
    Body,
    /// A saddle.
    Saddle,
}

/// What a slot holds now.
pub type Equipped = (EquipmentSlot, Option<ItemStack>);

/// One change of what a client knows. The tab list names players by UUID; entities are named
/// by their stable kernel ID, which the edge maps to the client's.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Tracked {
    /// Add the player to the tab list, or change its entry there.
    List(Box<super::TabListing>),
    /// Take the player off the tab list.
    Unlist(Uuid),
    /// A change of the locator bar.
    Waypoint(Box<WaypointChange>),
    /// An event of an entity in view, by vanilla's number, such as a snowball that bursts.
    /// It goes before the entity's removal.
    Status {
        /// The entity.
        id: u64,
        /// Vanilla's entity event.
        event: i8,
    },
    /// An entity came into view.
    Spawn(Arc<EntitySpawn>),
    /// An entity in view changed. Every client that sees it gets the same value.
    Update(Arc<EntityUpdate>),
    /// Who rides an entity. It follows the spawns of the same tick.
    Passengers {
        /// The entity that is ridden, `None` for the client's own player.
        vehicle: Option<u64>,
        /// Its riders, in seat order, `None` for the client's own player; empty when the
        /// last one left.
        riders: Vec<Option<u64>>,
    },
    /// Who holds the leash of an entity in view. It follows the spawns of the same tick.
    Leash {
        /// The entity on the leash.
        id: u64,
        /// Who holds it; `None` takes the leash off.
        holder: Option<LeashHolder>,
    },
    /// The instance corrects what this client's own player does.
    Stance {
        /// The client's own player.
        uuid: Uuid,
        /// What it does now.
        stance: Stance,
    },
    /// An entity picks up an item or an orb, which leaves the view right after.
    Collect {
        /// The entity that goes.
        item: u64,
        /// The player who takes it.
        collector: Uuid,
        /// How many of it.
        amount: u32,
    },
    /// What an entity in view holds and wears: the slots that are filled when it comes into
    /// view, then the slots that change.
    Equipment {
        /// The entity.
        id: u64,
        /// The slots.
        slots: Vec<Equipped>,
    },
    /// The attributes of an entity in view, by its ID, that its client needs.
    Attributes(u64, Vec<AttributeState>),
    /// An entity in view turns its head, as only this client is shown it.
    Turn {
        /// The entity.
        id: u64,
        /// Degrees.
        yaw: f32,
        /// Degrees.
        pitch: f32,
    },
    /// An entity in view, or the client's own player, swings an arm.
    Swing {
        /// The entity; `None` for the client's own player.
        id: Option<u64>,
        /// Which arm.
        hand: Hand,
        /// How it moves.
        animation: SwingAnimation,
    },
    /// How far an entity in view has mined a block.
    Cracks {
        /// The entity that mines.
        id: u64,
        /// The block.
        block: [i32; 3],
        /// 0 to 9, or `None` when it stopped.
        stage: Option<u8>,
    },
    /// An entity died: it falls over.
    Died(u64),
    /// An entity in view was hurt.
    Hurt {
        /// The entity.
        id: u64,
        /// How.
        hurt: Hurt,
    },
    /// The entity left view.
    Despawn(u64),
    /// The client views through an entity that it shows, or `None` for its own player.
    Camera {
        /// The client's own player.
        player: Uuid,
        /// The entity.
        target: Option<u64>,
    },
}
