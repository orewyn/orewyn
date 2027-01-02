//! One entity of a structure, by the reader and writer of the chunk list of its kind.

use orewyn_shared::world::BlockRegistry;

use super::{boat, entities, falling, minecart, placed};
use crate::model::StructureThing;
use crate::wire::{Nbt, NbtCompound};

const WHAT: &str = "a structure";

/// In the order in which a chunk takes its entity list apart.
pub(crate) fn structure_entity(
    mut nbt: NbtCompound,
    blocks: &BlockRegistry,
) -> Option<StructureThing> {
    // A file needs no UUID, as vanilla gives each placed copy a new one.
    if nbt.get("UUID").is_none() {
        nbt.insert("UUID", Nbt::IntArray(vec![0; 4]));
    }
    if let Some(entity) = entities::one(&nbt) {
        return Some(StructureThing::Entity(Box::new(entity)));
    }
    if let Some(placed) = placed::one(&nbt) {
        return Some(StructureThing::Placed(placed));
    }
    // A cart or a block in the air keeps what it was read from, so a copy would keep its
    // UUID. Without one, whatever reads the saved world next draws a new one.
    nbt.remove("UUID");
    if let Some(fall) = falling::fall(blocks, &nbt, WHAT) {
        return Some(StructureThing::Fall(fall));
    }
    // `ponytail:` a structure seats nobody, so the riders of a cart or a boat of a file are
    // left out. Upgrade path: a structure places them and board them as a loaded chunk does.
    nbt.remove("Passengers");
    let boat = boat::boat(&nbt).map(StructureThing::Boat);
    boat.or_else(|| minecart::cart(&nbt).map(StructureThing::Cart))
}

/// The NBT of a thing that a structure places, or `None` if a file cannot hold it.
#[must_use]
pub fn structure_compound(thing: &StructureThing, blocks: &BlockRegistry) -> Option<NbtCompound> {
    match thing {
        StructureThing::Placed(placed) => placed::saved_entity(placed),
        StructureThing::Cart(cart) => minecart::compound(cart, WHAT).ok(),
        StructureThing::Boat(boat) => boat::compound(boat, WHAT).ok(),
        StructureThing::Fall(fall) => falling::compound(blocks, fall, WHAT).ok(),
        StructureThing::Entity(entity) => entities::compound::write(entity, WHAT).ok(),
    }
}
