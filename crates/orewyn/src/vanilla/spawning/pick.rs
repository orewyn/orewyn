//! Which type the cycle tries at a place.

use std::borrow::Cow;

use super::Category;
use super::cycle::Run;
use super::data::Entry;
use super::plugin;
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

    /// The list of the biome at `pos`, with the entries of the plugins' rules.
    pub(super) fn list(&self, category: Category, pos: [i32; 3]) -> Option<Cow<'a, [Entry]>> {
        let id = self.view.biome(pos)?;
        let data = &self.spawning.data;
        let biome = data.biomes.get(id as usize)?;
        let mut list = biome
            .lists
            .get(category.name())
            .map_or(Cow::Borrowed(&[][..]), |l| Cow::Borrowed(l.as_slice()));
        for entry in plugin::entries(data, self.cycle.rules, category, id) {
            list.to_mut().push(entry);
        }
        Some(list)
    }
}
