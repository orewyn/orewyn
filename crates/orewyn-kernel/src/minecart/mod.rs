//! Minecarts: the carts of each world, their ride along rails and what players do to them
//! ([ADR-0395](../../../../docs/adr/ADR-0395-minecarts.md)). The physics is vanilla's old minecart
//! behaviour; the experimental one is not built.
//!
//! Only a plugin seats a rider
//! ([ADR-0818](../../../../docs/adr/ADR-0818-plugins-seat-riders-on-boats-and-minecarts.md));
//! the passenger controls are Fallow's ([fallow#299](https://github.com/orewyn/fallow/issues/299)).
//! Plugins only list carts (`host:entities/read.placed`).

mod claimed;
mod damage;
mod deeds;
mod dispenser;
mod held;
mod kind;
mod lit;
mod push;
pub(crate) mod rail;
mod ride;
mod saved;
mod step;
mod tnt;
mod use_cart;

use orewyn_shared::world::CartKind;

use crate::kernel::entities::Gravity;
use crate::kernel::store::EntityId;

use crate::kernel::vehicle::{Crew, Fleet, ShownName, Wobble};
pub(crate) use crate::kernel::vehicle::{block_of, chunk_at};
use crate::model::{AppearanceFormat, Metadata, MetadataValue, Text};

/// The width and height of a minecart.
// Vanilla states them as `float`, and the physics sees what that rounds to.
pub(crate) const WIDTH: f64 = 0.98_f32 as f64;
pub(crate) const HEIGHT: f64 = 0.7_f32 as f64;

/// Whether a furnace cart burns, after the two display fields of a cart.
const HAS_FUEL: u8 = 13;

/// The UUID of the cart `number` of `world`.
pub(crate) fn uuid_of(world: &str, number: u64) -> uuid::Uuid {
    Fleet::<Cart>::uuid(world, number)
}

/// What one move of a cart ran into.
#[derive(Debug, Clone, Copy, Default)]
struct Impact {
    /// Whether something stopped it sideways.
    sideways: bool,
    /// The fall that ended on the ground.
    landed: Option<f64>,
}

/// One minecart.
#[derive(Debug, Clone)]
pub(crate) struct Cart {
    pub kind: CartKind,
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    gravity: Gravity,
    /// Whether the yaw is turned around, as the cart rides backwards.
    pub flipped: bool,
    pub wobble: Wobble,
    /// What the last move ran into.
    impact: Impact,
    /// A plugin wrote its data, and its clients have yet to hear of it.
    pub redescribed: bool,
    /// Who lit a TNT cart, for its explosion. No save keeps it.
    owner: Option<EntityId>,
    /// What the saved entity had that the kernel does not read.
    nbt: Vec<u8>,
    name: ShownName,
    crew: Crew,
}

impl Cart {
    /// A new cart at rest.
    pub(crate) fn at(position: [f64; 3]) -> Self {
        Self {
            kind: CartKind::Plain,
            position,
            velocity: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            gravity: Gravity::Pulls,
            flipped: false,
            wobble: Wobble::default(),
            impact: Impact::default(),
            redescribed: false,
            owner: None,
            nbt: Vec::new(),
            name: ShownName::default(),
            crew: Crew::default(),
        }
    }

    /// The custom name that it shows, if it has one.
    pub(crate) fn shown_name(&self, format: Option<&dyn AppearanceFormat>) -> Option<Text> {
        self.name.text(format, self.kind.id(), &self.nbt)
    }

    /// What a save keeps of the cart that a tick can change.
    pub(crate) fn saved_bits(&self) -> impl PartialEq + use<> {
        let [x, y, z] = self.position;
        let [vx, vy, vz] = self.velocity;
        let numbers = [x, y, z, vx, vy, vz].map(f64::to_bits);
        (numbers, self.yaw.to_bits(), self.flipped, self.kind.bits())
    }

    /// The values of its synchronised data.
    pub(crate) fn metadata(&self, format: Option<&dyn AppearanceFormat>) -> Vec<Metadata> {
        let mut data = self.wobble.metadata().to_vec();
        data.extend_from_slice(self.name.metadata(format, self.kind.id(), &self.nbt));
        if let CartKind::Furnace { fuel, .. } = self.kind {
            data.push((HAS_FUEL, MetadataValue::Bool(fuel > 0)));
        }
        data.extend(self.gravity.told());
        data
    }
}

/// The minecarts of one world.
pub(crate) type Carts = Fleet<Cart>;
