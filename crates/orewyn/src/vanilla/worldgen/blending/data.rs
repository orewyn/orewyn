//! `BlendingData`: the surface heights, the densities and the biomes of an old chunk, in the
//! columns along the sides that face new chunks, one every 4 blocks.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::provider::OldChunk;

use super::ground::Ground;
use super::reader::Reader;
use crate::vanilla::worldgen::math::java;

/// The columns inside the chunk on its north and west sides (x or z 0), and those on the
/// far sides of its east and south edge (x or z 4).
const COLUMNS: usize = 16;
const INSIDE: usize = 7;

/// The column at cell `(x, z)` on the north or west side.
fn inside(x: usize, z: usize) -> usize {
    3 + z - x
}

/// The column at cell `(x, z)` on the east or south side.
fn outside(x: usize, z: usize) -> usize {
    INSIDE + x + 4 - z
}

/// The cell of column `i` in its chunk.
pub(super) fn cell(i: usize) -> (i32, i32) {
    let (x, z) = if i < INSIDE {
        (3_usize.saturating_sub(i), i.saturating_sub(3))
    } else {
        let off = i - INSIDE;
        (4 - 4_usize.saturating_sub(off), 4 - off.saturating_sub(4))
    };
    (java::count(x), java::count(z))
}

/// `BlendingData` of one old chunk, computed for the sides that face new chunks.
pub(super) struct BlendingData {
    pub(super) min_section: i32,
    pub(super) max_section: i32,
    heights: [f32; COLUMNS],
    /// From cell `column_min_y` up, one every 8 blocks.
    densities: [Option<Vec<f32>>; COLUMNS],
    biomes: [Option<Vec<Arc<str>>>; COLUMNS],
}

/// The offsets of the chunks next to an old one that are new, in x and z.
#[derive(Default)]
pub(super) struct NewSides(pub(super) BTreeSet<(i32, i32)>);

impl NewSides {
    /// The columns to compute, as `(column, block x, block z)`.
    fn columns(&self) -> Vec<(usize, i32, i32)> {
        let new = |dx, dz| self.0.contains(&(dx, dz));
        let (north, south, west, east) = (new(0, -1), new(0, 1), new(-1, 0), new(1, 0));
        let mut out = Vec::new();
        let quarter = |i: usize| java::count(i * 4);
        if north || west || new(-1, -1) {
            out.push((inside(0, 0), 0, 0));
        }
        if north {
            out.extend((1..4).map(|i| (inside(i, 0), quarter(i), 0)));
        }
        if west {
            out.extend((1..4).map(|i| (inside(0, i), 0, quarter(i))));
        }
        if east {
            out.extend((1..4).map(|i| (outside(4, i), 15, quarter(i))));
        }
        if south {
            out.extend((0..4).map(|i| (outside(i, 4), quarter(i), 15)));
        }
        if east && new(1, -1) {
            out.push((outside(4, 0), 15, 0));
        }
        if east && south && new(1, 1) {
            out.push((outside(4, 4), 15, 15));
        }
        out
    }
}

impl BlendingData {
    pub(super) fn new(
        old: &OldChunk,
        sides: &NewSides,
        ground: &Ground,
        biomes: &BiomeRegistry,
    ) -> Result<Self, String> {
        let mut heights = [f32::MAX; COLUMNS];
        if let Some(saved) = &old.heights
            && saved.len() == COLUMNS
        {
            heights.copy_from_slice(saved);
        }
        let mut data = Self {
            min_section: old.min_section,
            max_section: old.max_section,
            heights,
            densities: Default::default(),
            biomes: Default::default(),
        };
        let reader = Reader {
            old,
            ground,
            biomes,
        };
        for (i, x, z) in sides.columns() {
            if data.heights[i] >= f32::MAX {
                data.heights[i] = java::i2f(reader.height(x, z));
            }
            let height = java::f2i(data.heights[i].floor());
            data.densities[i] = Some(reader.densities(x, z, height));
            data.biomes[i] = Some(reader.biomes(x, z)?);
        }
        Ok(data)
    }

    /// The column of cell `(x, z)`, from 0 to 4, if it lies on an edge of the chunk.
    fn column(x: i32, z: i32) -> Option<usize> {
        let (x, z) = (usize::try_from(x).ok()?, usize::try_from(z).ok()?);
        if x == 4 || z == 4 {
            Some(outside(x, z))
        } else {
            (x == 0 || z == 0).then(|| inside(x, z))
        }
    }

    /// The heights as `blending_data` saves them, `f32::MAX` where none is computed.
    pub(super) fn saved_heights(&self) -> &[f32] {
        &self.heights
    }

    pub(super) fn height(&self, x: i32, z: i32) -> Option<f32> {
        let height = self.heights[Self::column(x, z)?];
        (height < f32::MAX).then_some(height)
    }

    /// The density at cell `y` (8 blocks) of the column, a tenth of the stored value.
    pub(super) fn density(&self, x: i32, y: i32, z: i32) -> Option<f32> {
        if y == self.min_section * 2 {
            return Some(0.1);
        }
        let column = self.densities[Self::column(x, z)?].as_ref()?;
        let i = usize::try_from(y - (self.min_section * 2 + 1)).ok()?;
        column.get(i).map(|d| d * 0.1)
    }

    /// Every known height, as `(cell x, cell z, height)`.
    pub(super) fn heights(&self) -> impl Iterator<Item = (i32, i32, f32)> {
        (0..COLUMNS)
            .filter(|i| self.heights[*i] < f32::MAX)
            .map(|i| (cell(i).0, cell(i).1, self.heights[i]))
    }

    /// The densities at cells `from` up to `to`, as `(cell x, cell y, cell z, density)`.
    pub(super) fn densities(
        &self,
        from: i32,
        to: i32,
    ) -> impl Iterator<Item = (i32, i32, i32, f32)> {
        let min = self.min_section * 2 + 1;
        self.densities
            .iter()
            .enumerate()
            .filter_map(|(i, column)| Some((cell(i), column.as_ref()?)))
            .flat_map(move |((x, z), column)| {
                let end = usize::try_from(to - min).unwrap_or(0).min(column.len());
                let start = usize::try_from(from - min).unwrap_or(0).min(end);
                (start..end).map(move |y| (x, min + java::count(y), z, column[y] * 0.1))
            })
    }

    /// The biomes at quart `y`, as `(cell x, cell z, biome)`.
    pub(super) fn biomes(&self, y: i32) -> impl Iterator<Item = (i32, i32, &Arc<str>)> {
        let i = usize::try_from(y - self.min_section * 4).ok();
        self.biomes
            .iter()
            .enumerate()
            .filter_map(move |(column, biomes)| {
                let biome = biomes.as_ref()?.get(i?)?;
                Some((cell(column).0, cell(column).1, biome))
            })
    }
}
