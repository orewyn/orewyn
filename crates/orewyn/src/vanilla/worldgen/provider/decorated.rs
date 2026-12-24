//! The served chunk with its features: its terrain, and what the decorations of the 3 by 3
//! chunks around it changed in it, in the chunk model.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::Chunk;

use super::convert::MAPS;
use super::half_made::half_made;
use super::memo::State;
use super::{Local, VanillaGenerator, convert, entities, order};
use crate::vanilla::worldgen::features::{ChunkChanges, ChunkData, Decoration, PackedChunk};

/// Decorations by the chunk that each decorated.
type Decorations = Vec<((i32, i32), Arc<Decoration>)>;

/// The chunks beside `pos` that the marks of `changed` at its borders look into.
fn beside<'a>(
    changed: impl Iterator<Item = &'a ChunkChanges>,
    (cx, cz): (i32, i32),
) -> BTreeSet<(i32, i32)> {
    let step = |v: i32| match v & 15 {
        0 => Some(-1),
        15 => Some(1),
        _ => None,
    };
    changed
        .flat_map(ChunkChanges::marks)
        .flat_map(|&[x, _, z]| {
            let west_east = step(x).map(|d| (cx + d, cz));
            west_east.into_iter().chain(step(z).map(|d| (cx, cz + d)))
        })
        .collect()
}

/// What `decorations` changed in the chunk at `pos`, in their order.
fn changes(decorations: &Decorations, pos: (i32, i32)) -> impl Iterator<Item = &ChunkChanges> {
    decorations
        .iter()
        .filter_map(move |(at, d)| d.of((pos.0 - at.0, pos.1 - at.1)))
}

impl VanillaGenerator {
    /// Fills `chunk` with the terrain, features, biomes and heightmaps of its position.
    pub(super) fn decorated_into(
        &self,
        seed: i64,
        structures: bool,
        chunk: &mut Chunk,
    ) -> Result<(), String> {
        self.with_local(seed, structures, |local| {
            self.decorate_local(local, structures, chunk)
        })?
    }

    /// The chunk at `pos` as the terrain step leaves it.
    fn undecorated(
        &self,
        local: &Local,
        structures: bool,
        pos: (i32, i32),
    ) -> Result<ChunkData, String> {
        if let Some(old) = self.old_chunk(pos) {
            return Ok(local.world.borrow().stored(&old.chunk));
        }
        let key = (local.seed, structures, pos);
        let packed = self.terrain.get_or_make(key, || {
            let world = local.world.borrow();
            let terrain = world.terrain();
            let around = self.shaping(local, terrain, pos)?;
            let (buffer, biomes) = terrain
                .generate_bearded(pos.0, pos.1, around.beard.as_ref())
                .map_err(|e| format!("{} chunk {} {}: {e}", self.stem.id, pos.0, pos.1))?;
            Ok(PackedChunk::new(&world.undecorated(pos, &buffer, biomes)))
        })?;
        Ok(packed.unpack())
    }

    /// The decorations of the chunks `of`, in the order of `of`.
    fn decorations(
        &self,
        local: &Local,
        structures: bool,
        of: Vec<(i32, i32)>,
    ) -> Result<Decorations, String> {
        of.into_iter()
            .map(|pos| Ok((pos, self.decoration(local, structures, pos)?)))
            .collect()
    }

    /// Makes what is missing for the decorations of `of`, taking whatever is ready and that no
    /// other worker is making, so that workers that need the same decorations share the work and
    /// do not queue for it. This only orders the work: [`Self::decoration`] would make it too.
    fn share_work(
        &self,
        local: &Local,
        structures: bool,
        of: Vec<(i32, i32)>,
    ) -> Result<(), String> {
        let state = |pos: (i32, i32)| self.decorations.state(&(local.seed, structures, pos));
        let mut missing = Vec::new();
        let mut seen = BTreeSet::new();
        let mut open = of;
        while let Some(pos) = open.pop() {
            if seen.insert(pos) && state(pos) != State::Made {
                missing.push(pos);
                open.extend(order::before(pos));
            }
        }
        while !missing.is_empty() {
            let mut made = false;
            for pos in &missing {
                let ready = state(*pos) == State::Missing
                    && order::before(*pos).iter().all(|p| state(*p) == State::Made);
                if ready {
                    self.decoration(local, structures, *pos)?;
                    made = true;
                }
            }
            missing.retain(|pos| state(*pos) != State::Made);
            // Nothing is ready: wait for one that another worker is making.
            if let Some(pos) = missing
                .iter()
                .find(|p| !made && state(**p) == State::Making)
            {
                self.decoration(local, structures, *pos)?;
            } else if !made {
                // One was dropped as it was made: the caller makes it when it asks.
                break;
            }
        }
        Ok(())
    }

    /// What decorating the chunk at `pos` changes. It depends on the decorations that come
    /// before it around it, and so on those before them; each is made once.
    fn decoration(
        &self,
        local: &Local,
        structures: bool,
        pos: (i32, i32),
    ) -> Result<Arc<Decoration>, String> {
        let key = (local.seed, structures, pos);
        self.decorations.get_or_make(key, || {
            if self.old_chunk(pos).is_some_and(|old| !half_made(&old)) {
                return Ok(Decoration::none());
            }
            let earlier = self.decorations(local, structures, order::before(pos))?;
            let around = order::writers(pos)
                .into_iter()
                .map(|at| Ok((at, self.undecorated(local, structures, at)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let mut world = local.world.borrow_mut();
            world.clear();
            for (at, terrain) in around {
                world.load(at, terrain, changes(&earlier, at));
            }
            world
                .record(pos.0, pos.1)
                .map_err(|e| format!("{} chunk {} {}: {e}", self.stem.id, pos.0, pos.1))
        })
    }

    fn decorate_local(
        &self,
        local: &Local,
        structures: bool,
        chunk: &mut Chunk,
    ) -> Result<(), String> {
        let id = self.stem.id;
        let pos = (chunk.pos.x, chunk.pos.z);
        let (cx, cz) = pos;
        self.share_work(local, structures, order::writers(pos))?;
        let writers = self.decorations(local, structures, order::writers(pos))?;
        let terrain = self.undecorated(local, structures, pos)?;
        let beside = beside(changes(&writers, pos), pos)
            .into_iter()
            .map(|at| Ok((at, self.undecorated(local, structures, at)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let mut world = local.world.borrow_mut();
        world.clear();
        world.load(pos, terrain, changes(&writers, pos));
        // ponytail: a chunk beside this one gets the decorations that also write into this one,
        // not its other writers, so a support that only those place is missed. Upgrade path:
        // decorate the 5 by 5 chunks around before promotion, as vanilla does.
        for (at, terrain) in beside {
            world.load(at, terrain, changes(&writers, at));
        }
        world.promote(pos);
        let air = self.blocks.state_id("minecraft:air", &[]).ok_or("no air")?;
        let extent = chunk.dimension;
        let heights = extent.min_y..=extent.min_y + extent.height - 1;
        // Feature states are the block state IDs of the vanilla report.
        convert::states_into(chunk, heights, air, |x, y, z| Ok(world.state(x, y, z)))?;
        let data = world
            .region()
            .chunk(pos)
            .ok_or_else(|| format!("{id}: chunk {cx} {cz} was not generated"))?;
        convert::biomes(chunk, data.biomes(), &self.biomes)?;
        if let Some(encode) = self.encode_entity {
            convert::block_entities(chunk, data, encode);
            entities::write(chunk, data, encode, self.read_entity);
        }
        for (kind, map) in MAPS {
            let heights = world
                .region()
                .fresh_heights(pos, map)
                .ok_or_else(|| format!("{id}: no heights for chunk {cx} {cz}"))?;
            let mut out = [0_u16; 256];
            for (to, from) in out.iter_mut().zip(heights) {
                *to = u16::try_from(from).unwrap_or(0);
            }
            chunk.heightmaps.set_map(kind, out);
        }
        // The structure data of this chunk is saved with it, whether or not its terrain is kept.
        chunk.opaque = self.saved(local, world.terrain(), pos, Some(data))?;
        if let (Some(encode), Some(keep)) = (self.encode_entity, self.keep_entities) {
            keep(&mut chunk.opaque, &entities::mobs(data, encode))?;
        }
        if let Some(old) = self.old_chunk(pos).filter(|old| half_made(old)) {
            self.border_ticks(world.region(), &old, chunk);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{ChunkData, beside};
    use crate::vanilla::worldgen::biome::ChunkBiomes;

    /// A served chunk is promoted alone, so a mark at its border needs the chunk beside it.
    #[test]
    fn a_mark_at_a_border_names_the_chunk_beside_it() {
        let biomes = ChunkBiomes::new((1, 1), (0, 16), 0, |_, _, _| "minecraft:plains".into());
        let before = ChunkData::new(vec![0; 4096], biomes.into());
        let mut after = before.clone();
        after
            .post_process
            .extend([[16, 3, 20], [20, 3, 31], [24, 3, 24]]);
        let changes = after.changes_since(&before);
        let found = beside(std::iter::once(&changes), (1, 1));
        assert_eq!(found, BTreeSet::from([(0, 1), (1, 2)]));
    }
}
