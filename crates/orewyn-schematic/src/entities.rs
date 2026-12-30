//! The entities of a box: every list of a chunk that holds some.

use orewyn_shared::world::BlockPos;
use std::collections::BTreeMap;

use orewyn_shared::schematic::Entity;
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, PlacedBody};

use orewyn_anvil::structure_compound;
use orewyn_model::model::StructureThing;
use orewyn_model::wire::{Nbt, encode_to_vec};

/// Those in a block of the box, at their places from `min`, with their riders in them. A
/// hanging entity is in the block that it occupies.
pub(super) fn entities(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    (min, max): ([i32; 3], [i32; 3]),
    blocks: &BlockRegistry,
) -> Vec<Entity> {
    let inside = |p: [i32; 3]| (0..3).all(|i| (min[i]..=max[i]).contains(&p[i]));
    chunks
        .values()
        .flat_map(things)
        .filter(|thing| inside(thing.block()))
        .filter_map(|thing| entity(thing, min, blocks))
        .collect()
}

fn things(chunk: &Chunk) -> impl Iterator<Item = StructureThing> {
    let placed = chunk.placed.iter().flatten().cloned();
    let carts = chunk.minecarts.iter().flatten().cloned();
    let boats = chunk.boats.iter().flatten().cloned();
    let falls = chunk.falling.iter().flatten().cloned();
    let others = chunk.entities.iter().flatten().cloned();
    placed
        .map(StructureThing::Placed)
        .chain(carts.map(StructureThing::Cart))
        .chain(boats.map(StructureThing::Boat))
        .chain(falls.map(StructureThing::Fall))
        .chain(others.map(|e| StructureThing::Entity(Box::new(e))))
}

fn entity(mut thing: StructureThing, min: [i32; 3], blocks: &BlockRegistry) -> Option<Entity> {
    let from_min = |block: &mut BlockPos| {
        let at = <[i32; 3]>::from(*block);
        *block = [0, 1, 2].map(|i| at[i] - min[i]).into();
    };
    thing.moved(|p| [0, 1, 2].map(|i| p[i] - f64::from(min[i])));
    if let StructureThing::Placed(placed) = &mut thing {
        match &mut placed.body {
            PlacedBody::Frame(frame) => from_min(&mut frame.block),
            PlacedBody::Painting { block, .. } => from_min(block),
            PlacedBody::Stand(_) | PlacedBody::Crystal { .. } | PlacedBody::Cushion { .. } => {}
        }
    }
    let pos = thing.position();
    let mut data = structure_compound(&thing, blocks)?;
    let Some(Nbt::String(id)) = data.remove("id") else {
        return None;
    };
    data.remove("Pos");
    Some(Entity {
        pos: pos.into(),
        id,
        data: encode_to_vec(&data),
    })
}
