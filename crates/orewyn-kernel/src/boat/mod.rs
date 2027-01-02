//! Boats and rafts ([ADR-0500](../../../../docs/adr/ADR-0500-boats-and-riding.md)). The client of
//! the rider who steers moves a boat, and the kernel checks the move; an empty boat floats,
//! falls and slides here (`AbstractBoat`). As in vanilla, a fall harms neither a boat nor its
//! riders ([ADR-2871](../../../../docs/adr/ADR-2871-boats-break-lily-pads-and-take-no-fall-damage.md)).

mod crowd;
mod dispenser;
pub(crate) mod drive;
pub(crate) mod float;
mod ground;
mod harm;
mod held;
mod place;
mod report;
mod saved;
mod surroundings;
mod tick;
mod use_boat;

use orewyn_shared::world::{BoatKind, SavedLeash};

use crate::kernel::entities::Gravity;
use crate::kernel::store::EntityId;
use crate::kernel::vehicle::{Crew, Fleet, ShownName, Wobble, cargo};
use crate::model::item::{ContainerData, CustomName, ItemData};
use crate::model::{AppearanceFormat, Metadata, MetadataValue, Text};

/// The width and height of a boat.
// Vanilla states them as `float`, and the physics sees what that rounds to.
pub(crate) const WIDTH: f64 = 1.375_f32 as f64;
pub(crate) const HEIGHT: f64 = 0.5625_f32 as f64;

/// The index of the left paddle in the data; the right one follows it.
const PADDLES: u8 = 11;
/// The index of the ticks until a bubble column moves it.
const BUBBLE_TIME: u8 = 13;

/// One boat.
#[derive(Debug, Clone)]
pub(crate) struct Boat {
    pub kind: BoatKind,
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    gravity: Gravity,
    pub paddles: [bool; 2],
    pub wobble: Wobble,
    /// Whether the last tick changed what the clients show of the paddles.
    pub paddled: bool,
    /// Who holds its leash.
    pub leash: Option<EntityId>,
    /// The leash as it is saved: what a loaded boat was tied to, until it holds it again.
    pub tied: Option<SavedLeash>,
    bubble: surroundings::Bubble,
    /// Whether the last tick changed how long a bubble column still takes.
    pub bubble_changed: bool,
    /// Where it was when the tick began, from which a rider's moves are measured.
    start: [f64; 3],
    /// Where it was when it last felt the blocks, from where it breaks lily pads. A teleport
    /// clears it.
    pub felt: Option<[f64; 3]>,
    water: float::Water,
    /// Ticks that it has been under water.
    drowned: u32,
    /// Every field of the saved entity, a chest boat's items among them.
    nbt: Vec<u8>,
    name: ShownName,
    crew: Crew,
}

pub(crate) use float::Sea;
pub(crate) use report::Seen;

/// The boats of one world.
pub(crate) type Boats = Fleet<Boat>;

impl Boat {
    pub(crate) fn at(kind: BoatKind, position: [f64; 3], yaw: f32) -> Self {
        Self {
            kind,
            position,
            velocity: [0.0; 3],
            yaw,
            pitch: 0.0,
            on_ground: false,
            gravity: Gravity::Pulls,
            paddles: [false; 2],
            wobble: Wobble::default(),
            paddled: false,
            leash: None,
            tied: None,
            bubble: surroundings::Bubble::default(),
            bubble_changed: false,
            start: position,
            felt: None,
            water: float::Water::default(),
            drowned: 0,
            nbt: Vec::new(),
            name: ShownName::default(),
            crew: Crew::default(),
        }
    }

    /// The same boat with the custom name of the item that it comes from.
    pub(crate) fn with_name(mut self, name: Option<&CustomName>) -> Self {
        if let Some(nbt) = name.and_then(|n| n.on_entity(&self.nbt)) {
            self.nbt = nbt;
        }
        self
    }

    /// The custom name that it shows, if it has one.
    pub(crate) fn shown_name(&self, format: Option<&dyn AppearanceFormat>) -> Option<Text> {
        self.name.text(format, self.kind.id(), &self.nbt)
    }

    /// The values of its synchronised data.
    pub(crate) fn metadata(&self, format: Option<&dyn AppearanceFormat>) -> Vec<Metadata> {
        let mut data = self.wobble.metadata().to_vec();
        data.extend_from_slice(self.name.metadata(format, self.kind.id(), &self.nbt));
        for (index, &paddle) in (PADDLES..).zip(&self.paddles) {
            data.push((index, MetadataValue::Bool(paddle)));
        }
        data.push((BUBBLE_TIME, MetadataValue::Int(self.bubble.ticks())));
        data.extend(self.gravity.told());
        data
    }

    /// What its chest holds; nothing for a boat without one.
    pub(crate) fn contents(&self, items: &ItemData) -> ContainerData {
        cargo::contents(&self.nbt, items)
    }

    pub(crate) fn set_contents(&mut self, items: &ItemData, data: &ContainerData) {
        if self.kind.has_chest() {
            cargo::set_contents(&mut self.nbt, items, self.kind.id(), data);
        }
    }

    pub(crate) fn take_loot(&mut self, items: &ItemData) -> Option<(String, i64)> {
        cargo::take_loot(&mut self.nbt, items)
    }

    /// What a save keeps of the boat that a tick can change.
    pub(crate) fn saved_bits(&self) -> ([u64; 6], u32) {
        let [x, y, z] = self.position;
        let [vx, vy, vz] = self.velocity;
        ([x, y, z, vx, vy, vz].map(f64::to_bits), self.yaw.to_bits())
    }
}
