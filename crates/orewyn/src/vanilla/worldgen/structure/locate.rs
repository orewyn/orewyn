//! `findNearestMapStructure`: the lookup behind `/locate` and eyes of ender.

use super::placement::{Grid, potential_chunk};
use super::rings::NUDGE;
use super::world::WorldStructures;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// The nearest position found so far: its squared distance, itself and its structure.
type Best = Option<(i128, [i32; 3], usize)>;

fn distance(a: [i32; 3], b: [i32; 3]) -> i128 {
    a.iter().zip(b).map(|(a, b)| i128::from(a - b).pow(2)).sum()
}

fn keep(best: &mut Best, from: [i32; 3], at: [i32; 3], wanted: usize) {
    let d = distance(from, at);
    if best.is_none_or(|(old, ..)| d < old) {
        *best = Some((d, at, wanted));
    }
}

impl WorldStructures {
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
        let found = self.nearest_of(terrain, &[structure], from, radius)?;
        Ok(found.map(|(_, at)| at))
    }

    /// [`Self::nearest`] over several structures, as a tag means: also which one was found.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn nearest_of(
        &self,
        terrain: &TerrainGenerator,
        structures: &[&str],
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<(&str, [i32; 3])>, DataError> {
        let catalog = self.catalog();
        let wanted: Vec<usize> = structures
            .iter()
            .filter_map(|s| catalog.structure(s))
            .collect();
        let holds = |set: &usize| {
            catalog.sets[*set]
                .structures
                .iter()
                .any(|(s, _)| wanted.contains(s))
        };
        // A set that the dimension cannot have is not searched, so no ring positions are made.
        let sets = (0..catalog.sets.len()).filter(holds);
        let sets: Vec<usize> = sets.filter(|&set| self.possible(terrain, set)).collect();
        let mut best = None;
        for &set in &sets {
            if matches!(catalog.sets[set].placement.grid, Grid::Rings { .. }) {
                for &one in &wanted {
                    self.nearest_ring(terrain, (set, one), from, &mut best)?;
                }
            }
        }
        for r in 0..=radius {
            let mut found = false;
            for &set in &sets {
                found |= self.nearest_on_edge(terrain, (set, &wanted), from, r, &mut best)?;
            }
            if found {
                break;
            }
        }
        Ok(best.map(|(_, at, s)| (catalog.structures[s].id.as_str(), at)))
    }

    /// The nearest ring position that starts `wanted`; the first of equally near ones.
    /// Positions are moved to their biome nearest seat first, until no other seat can hold
    /// a nearer one.
    fn nearest_ring(
        &self,
        terrain: &TerrainGenerator,
        (set, wanted): (usize, usize),
        from: [i32; 3],
        best: &mut Best,
    ) -> Result<(), DataError> {
        let Some(rings) = self.rings(terrain, set) else {
            return Ok(());
        };
        // Vanilla picks the ring chunk by its centre at y 32, and reports its corner.
        let centre = |(x, z): (i32, i32)| [x * 16 + 8, 32, z * 16 + 8];
        let reach = NUDGE * 16;
        let at_least = |seat: (i32, i32)| {
            let c = centre(seat);
            let gap = |a: usize| ((c[a] - from[a]).abs() - reach).max(0);
            distance([gap(0), c[1], gap(2)], [0, from[1], 0])
        };
        let seats = (0..rings.len()).filter_map(|i| Some((at_least(rings.seat(i)?), i)));
        let mut seats: Vec<(i128, usize)> = seats.collect();
        seats.sort_unstable();
        let mut closest: Option<(i128, usize, (i32, i32))> = None;
        for (bound, index) in seats {
            if closest.is_some_and(|(d, ..)| d < bound) {
                break;
            }
            let Some(chunk) = rings.chunk(terrain, index) else {
                continue;
            };
            let d = distance(centre(chunk), from);
            if closest.is_none_or(|(old, first, _)| (d, index) < (old, first))
                && self.starts_with(terrain, set, wanted, chunk)?
            {
                closest = Some((d, index, chunk));
            }
        }
        if let Some((_, _, (x, z))) = closest {
            let offset = self.catalog().sets[set].placement.locate_offset;
            keep(
                best,
                from,
                [x * 16 + offset[0], offset[1], z * 16 + offset[2]],
                wanted,
            );
        }
        Ok(())
    }

    /// Looks at the cells `r` away from the one of `from`; the first hit of this set counts.
    fn nearest_on_edge(
        &self,
        terrain: &TerrainGenerator,
        (set, wanted): (usize, &[usize]),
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
                for &one in wanted {
                    if self.starts_with(terrain, set, one, chunk)? {
                        let [ox, oy, oz] = p.locate_offset;
                        let at = [chunk.0 * 16 + ox, oy, chunk.1 * 16 + oz];
                        keep(best, from, at, one);
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
