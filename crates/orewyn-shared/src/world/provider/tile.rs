//! A tile of a writing step, for a generator that takes one chunk at a time.

use alloc::collections::{BTreeMap, BTreeSet};

use super::{NeighbourRef, WorldCtx, WorldGenerator};
use crate::world::chunk::Chunk;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;
use crate::world::status::{Status, Step};

/// The chunks of `region` within the radius of `step` around `centre`.
fn around(
    region: &BTreeMap<ChunkPos, Chunk>,
    centre: ChunkPos,
    step: Step,
) -> impl Iterator<Item = NeighbourRef<'_>> {
    let radius = i32::from(step.radius);
    region.values().filter_map(move |chunk| {
        let (dx, dz) = (chunk.pos.x - centre.x, chunk.pos.z - centre.z);
        let near = (dx, dz) != (0, 0) && dx.abs() <= radius && dz.abs() <= radius;
        let (dx, dz) = (i8::try_from(dx).ok()?, i8::try_from(dz).ok()?);
        near.then_some(NeighbourRef { dx, dz, chunk })
    })
}

/// [`WorldGenerator::generate_tile`] with one [`WorldGenerator::generate_around`] for each
/// centre, which reads what those before it wrote.
///
/// # Errors
///
/// When the step of a chunk fails.
pub fn one_by_one<G: WorldGenerator + ?Sized>(
    generator: &G,
    world: &WorldCtx,
    region: &[&Chunk],
    centres: &[ChunkPos],
    step: Step,
) -> Result<Vec<Chunk>, String> {
    let mut region: BTreeMap<ChunkPos, Chunk> =
        region.iter().map(|c| (c.pos, (*c).clone())).collect();
    let mut changed = BTreeSet::new();
    for centre in centres {
        let chunk = region
            .get(centre)
            .cloned()
            .ok_or("a tile without one of its chunks")?;
        let near: Vec<NeighbourRef<'_>> = around(&region, *centre, step).collect();
        let made = generator.generate_around(world, chunk, step.status, &near)?;
        for mut chunk in made {
            let Some(before) = region.get(&chunk.pos) else {
                continue;
            };
            if chunk.pos == *centre {
                chunk.status = step.status;
            } else if before.status == Status::Full {
                continue;
            } else {
                chunk.status = before.status;
            }
            changed.insert(chunk.pos);
            region.insert(chunk.pos, chunk);
        }
    }
    region.retain(|pos, _| changed.contains(pos));
    Ok(region.into_values().collect())
}
