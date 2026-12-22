//! `findNearestMapStructure`: the lookup behind `/locate` and eyes of ender.

use super::placement::{Grid, potential_chunk};
use super::world::WorldStructures;
use crate::data::DataError;
use crate::terrain::TerrainGenerator;

/// The nearest position found so far, with its squared distance.
type Best = Option<(i128, [i32; 3])>;

fn distance(a: [i32; 3], b: [i32; 3]) -> i128 {
    a.iter().zip(b).map(|(a, b)| i128::from(a - b).pow(2)).sum()
}

fn keep(best: &mut Best, from: [i32; 3], at: [i32; 3]) {
    let d = distance(from, at);
    if best.is_none_or(|(old, _)| d < old) {
        *best = Some((d, at));
    }
}

impl WorldStructures {
    /// Whether `structure` really starts in `chunk` of `set`.
    fn starts_here(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        structure: usize,
        chunk: (i32, i32),
    ) -> Result<bool, DataError> {
        Ok(self
            .start(terrain, set, chunk)?
            .is_some_and(|s| s.structure == structure))
    }

    /// The position of the nearest start of `structure` (`namespace:name`) from `from`,
    /// searching `radius` placement cells in each direction. Ring placements (strongholds)
    /// ignore the radius, as vanilla does. `None` when there is none or no such structure.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn nearest(
        &self,
        terrain: &TerrainGenerator,
        structure: &str,
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, DataError> {
        let catalog = self.catalog();
        let Some(wanted) = catalog.structure(structure) else {
            return Ok(None);
        };
        let holds = |set: &usize| {
            catalog.sets[*set]
                .structures
                .iter()
                .any(|(s, _)| *s == wanted)
        };
        let sets: Vec<usize> = (0..catalog.sets.len()).filter(holds).collect();
        let mut best = None;
        for &set in &sets {
            if matches!(catalog.sets[set].placement.grid, Grid::Rings { .. }) {
                self.nearest_ring(terrain, (set, wanted), from, &mut best)?;
            }
        }
        for r in 0..=radius {
            let mut found = false;
            for &set in &sets {
                found |= self.nearest_on_edge(terrain, (set, wanted), from, r, &mut best)?;
            }
            if found {
                break;
            }
        }
        Ok(best.map(|(_, at)| at))
    }

    fn nearest_ring(
        &self,
        terrain: &TerrainGenerator,
        (set, wanted): (usize, usize),
        from: [i32; 3],
        best: &mut Best,
    ) -> Result<(), DataError> {
        let offset = self.catalog().sets[set].placement.locate_offset;
        let mut closest = None;
        for &(x, z) in self.rings(terrain, set).iter() {
            // Vanilla picks the ring chunk by its centre at y 32, and reports its corner.
            let d = distance([x * 16 + 8, 32, z * 16 + 8], from);
            if closest.is_none_or(|(old, _)| d < old)
                && self.starts_here(terrain, set, wanted, (x, z))?
            {
                closest = Some((d, [x * 16 + offset[0], offset[1], z * 16 + offset[2]]));
            }
        }
        if let Some((_, at)) = closest {
            keep(best, from, at);
        }
        Ok(())
    }

    /// Looks at the cells `r` away from the one of `from`; the first hit of this set counts.
    fn nearest_on_edge(
        &self,
        terrain: &TerrainGenerator,
        (set, wanted): (usize, usize),
        from: [i32; 3],
        r: i32,
        best: &mut Best,
    ) -> Result<bool, DataError> {
        let p = &self.catalog().sets[set].placement;
        let Grid::RandomSpread {
            spacing,
            separation,
            spread,
        } = p.grid
        else {
            return Ok(false);
        };
        let origin = (from[0] >> 4, from[2] >> 4);
        for x in -r..=r {
            for z in -r..=r {
                if x.abs() != r && z.abs() != r {
                    continue;
                }
                let cell = (origin.0 + spacing * x, origin.1 + spacing * z);
                let chunk =
                    potential_chunk(terrain.seed(), p.salt, (spacing, separation, spread), cell);
                if self.starts_here(terrain, set, wanted, chunk)? {
                    let [ox, oy, oz] = p.locate_offset;
                    keep(best, from, [chunk.0 * 16 + ox, oy, chunk.1 * 16 + oz]);
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
