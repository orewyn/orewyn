//! What a client is told about others: the tab list, and the entities in view
//! ([ADR-0151](../../docs/adr/ADR-0151-player-visibility-and-game-modes.md),
//! [ADR-0239](../../docs/adr/ADR-0239-tracking-in-the-tick.md)).

use std::sync::Arc;

use uuid::Uuid;

use super::combat::Hurt;
use super::waypoint::WaypointChange;
use super::{AttributeState, LeashHolder};

use crate::model::entity::{EntitySpawn, EntityUpdate, Metadata, MetadataValue, Pose};
use crate::model::interaction::Hand;
use crate::model::item::ItemStack;

/// What a player is doing with its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent bits of the client's state"
)]
pub struct Stance {
    /// Holds the sneak key.
    pub sneaking: bool,
    /// Sprints.
    pub sprinting: bool,
    /// Sprints in water.
    pub swimming: bool,
    /// Glides with an elytra.
    pub gliding: bool,
    /// The hand that uses an item: eats, drinks, draws, blocks and the like.
    #[serde(default)]
    pub hand: Option<Hand>,
    /// Shows flames.
    #[serde(default)]
    pub burning: bool,
    /// The head of the bed that the player lies in.
    #[serde(default)]
    pub sleeping: Option<[i32; 3]>,
    /// What status effects show on it.
    #[serde(default)]
    pub effects: EffectLook,
    /// Spins along, as with a Riptide trident.
    #[serde(default)]
    pub spinning: bool,
}

/// What others see of the status effects of an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct EffectLook {
    /// The effects that show particles, as [`crate::model::Effect::bit`]s.
    pub particles: u64,
    /// Those of them that are ambient, whose particles are fainter.
    pub faint: u64,
    /// Every active effect is ambient.
    pub ambient: bool,
    /// Invisibility.
    pub invisible: bool,
    /// Glowing.
    pub glowing: bool,
}

/// The index of a living entity's flags in its data, and the flag of a spin.
const LIVING_FLAGS: u8 = 8;
const SPINNING: i8 = 4;
const HAND_ACTIVE: i8 = 1;
const OFF_HAND_ACTIVE: i8 = 2;
/// The index of a living entity's sleeping position in its data.
const SLEEPING_POS: u8 = 14;

impl Stance {
    /// The entity data that shows the stance: the shared flags and the pose.
    #[must_use]
    pub fn metadata(self) -> Vec<Metadata> {
        let flags = i8::from(self.burning)
            | i8::from(self.sneaking) << 1
            | i8::from(self.sprinting) << 3
            | i8::from(self.swimming) << 4
            | i8::from(self.effects.invisible) << 5
            | i8::from(self.effects.glowing) << 6
            | if self.gliding { i8::MIN } else { 0 };
        let pose = if self.sleeping.is_some() {
            Pose::Sleeping
        } else if self.gliding {
            Pose::FallFlying
        } else if self.swimming {
            Pose::Swimming
        } else if self.sneaking {
            Pose::Crouching
        } else {
            Pose::Standing
        };
        let hand = match self.hand {
            Some(Hand::Main) => HAND_ACTIVE,
            Some(Hand::Off) => HAND_ACTIVE | OFF_HAND_ACTIVE,
            None => 0,
        };
        let spin = if self.spinning { SPINNING } else { 0 };
        vec![
            (0, MetadataValue::Byte(flags)),
            (6, MetadataValue::Pose(pose)),
            (LIVING_FLAGS, MetadataValue::Byte(hand | spin)),
            (
                10,
                MetadataValue::EffectParticles {
                    shown: self.effects.particles,
                    faint: self.effects.faint,
                },
            ),
            (11, MetadataValue::Bool(self.effects.ambient)),
            (SLEEPING_POS, MetadataValue::OptionalPos(self.sleeping)),
        ]
    }
}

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
    Spawn(Box<EntitySpawn>),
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
    /// An entity in view swings an arm.
    Swing {
        /// The entity.
        id: u64,
        /// Which arm.
        hand: Hand,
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
