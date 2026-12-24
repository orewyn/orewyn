//! The searches of `/locate`: vanilla's `findNearestMapStructure` and `findClosestBiome3d`.

use std::collections::BTreeSet;

use orewyn_shared::world::provider::{Found, WorldCtx};

use super::VanillaGenerator;
use crate::vanilla::worldgen::structure::{biome_tag, registry_tag};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// The search radius of `/locate structure`, in placement cells.
const CELLS: i32 = 100;
/// The search radius of `/locate biome` in blocks, and the steps between its samples.
const REACH: i32 = 6400;
const STEP: i32 = 32;
const HEIGHT_STEP: i32 = 64;

impl VanillaGenerator {
    pub(super) fn find_structure(
        &self,
        world: &WorldCtx,
        name: &str,
        from: [i32; 3],
    ) -> Result<Option<Found>, String> {
        let catalog = self.catalog()?;
        let ids: Vec<String> = if name.starts_with('#') {
            registry_tag(&catalog.root, "structure", name)
                .map_err(|_| format!("there is no structure tag `{name}`"))?
                .into_iter()
                .collect()
        } else if catalog.structure(name).is_some() {
            vec![name.to_owned()]
        } else {
            return Err(format!("there is no structure `{name}`"));
        };
        if !world.structures {
            return Ok(None);
        }
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.with_local(world.seed, world.structures, |local| {
            let structures = local.structures.as_ref().ok_or("no structures")?;
            let found = structures
                .nearest_of(local.world.borrow().terrain(), &ids, from, CELLS)
                .map_err(|e| format!("{}: {e}", self.stem.id))?;
            Ok(found.map(|(id, at)| Found {
                id: id.to_owned(),
                at,
            }))
        })?
    }

    pub(super) fn find_biome(
        &self,
        world: &WorldCtx,
        name: &str,
        from: [i32; 3],
    ) -> Result<Option<Found>, String> {
        let root = self.dir.join("data/minecraft");
        let wanted: BTreeSet<String> = if name.starts_with('#') {
            biome_tag(&root, name).map_err(|_| format!("there is no biome tag `{name}`"))?
        } else if root
            .join("worldgen/biome")
            .join(format!("{}.json", name.trim_start_matches("minecraft:")))
            .is_file()
        {
            BTreeSet::from([name.to_owned()])
        } else {
            return Err(format!("there is no biome `{name}`"));
        };
        self.with_terrain(world.seed, |terrain| closest(terrain, &wanted, from))
    }
}

/// The first sample, going outwards in a square spiral and then up and down from the height
/// of the sender, whose biome is wanted.
fn closest(
    terrain: &TerrainGenerator,
    wanted: &BTreeSet<String>,
    [x, y, z]: [i32; 3],
) -> Option<Found> {
    if !terrain.possible_biomes().iter().any(|b| wanted.contains(b)) {
        return None;
    }
    let dimension = terrain.stem().dimension;
    let low = dimension.min_y + 1;
    let heights = out_from(y, low, dimension.min_y + dimension.height, HEIGHT_STEP);
    let mut probe = terrain.biome_probe();
    for (dx, dz) in spiral(REACH / STEP) {
        let (bx, bz) = (x + dx * STEP, z + dz * STEP);
        for &by in &heights {
            let biome = probe.biome(bx >> 2, by >> 2, bz >> 2);
            if wanted.contains(&*biome) {
                return Some(Found {
                    id: biome.to_string(),
                    at: [bx, by, bz],
                });
            }
        }
    }
    None
}

/// `Mth.outFromOrigin`: `origin`, then one step above, one below, two above and so on, inside
/// `low..=high`.
fn out_from(origin: i32, low: i32, high: i32, step: i32) -> Vec<i32> {
    let origin = origin.clamp(low, high);
    let mut out = vec![origin];
    for n in 1.. {
        let (up, down) = (origin + n * step, origin - n * step);
        if up > high && down < low {
            break;
        }
        out.extend([up, down].into_iter().filter(|v| (low..=high).contains(v)));
    }
    out
}

/// `BlockPos.spiralAround(ZERO, radius, EAST, SOUTH)`: the columns of a square, from the
/// middle outwards.
fn spiral(radius: i32) -> impl Iterator<Item = (i32, i32)> {
    // East, south, west, north; a leg grows by one after every second turn.
    const TURNS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let mut at = (0, 0);
    let legs = (0..).flat_map(|leg: usize| std::iter::repeat_n(TURNS[leg % 4], leg / 2 + 1));
    std::iter::once((0, 0))
        .chain(legs.map(move |(dx, dz)| {
            at = (at.0 + dx, at.1 + dz);
            at
        }))
        .take_while(move |(x, z)| x.abs() <= radius && z.abs() <= radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_go_out_from_the_sender() {
        assert_eq!(out_from(64, -63, 320, 64), [64, 128, 0, 192, 256, 320]);
    }

    #[test]
    fn the_spiral_covers_the_square_from_the_middle() {
        let all: Vec<_> = spiral(1).collect();
        assert_eq!(all[..3], [(0, 0), (1, 0), (1, 1)]);
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 9);
    }
}
