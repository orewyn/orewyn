//! Which type the cycle tries at a place.

use super::category::Category;
use super::cycle::Run;
use super::data::Entry;
use crate::vanilla::worldgen::random::RandomSource;

impl<'a> Run<'a> {
    /// A type from the list of the biome, by weight.
    pub(super) fn pick(&mut self, category: Category, pos: [i32; 3]) -> Option<Entry> {
        let place = self.place(pos);
        let rare =
            category == Category::WaterAmbient && place.in_biomes("reduce_water_ambient_spawns");
        if rare && self.random.next_float() < 0.98 {
            return None;
        }
        let list = self.list(category, pos)?;
        let total: u32 = list.iter().map(|e| e.weight).sum();
        if total == 0 {
            return None;
        }
        let mut drawn = self
            .random
            .next_int_bounded(i32::try_from(total).unwrap_or(i32::MAX))
            .unsigned_abs();
        list.iter()
            .find(|e| {
                let found = drawn < e.weight;
                drawn = drawn.saturating_sub(e.weight);
                found
            })
            .copied()
    }

    pub(super) fn list(&self, category: Category, pos: [i32; 3]) -> Option<&'a [Entry]> {
        let biome = self.view.biome(pos)?;
        let biome = self.spawning.data.biomes.get(biome as usize)?;
        biome.lists.get(category.name()).map(Vec::as_slice)
    }
}
