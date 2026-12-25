//! Which type the cycle tries at a place.

use std::borrow::Cow;

use orewyn_shared::world::ChunkPos;

use super::Category;
use super::cycle::Run;
use super::data::Entry;
use super::plugin;
use super::structures::FORTRESS;
use crate::vanilla::worldgen::random::RandomSource;

impl<'a> Run<'a> {
    /// A type from the list of the place, by weight.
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

    /// The list at `pos`: that of the structure there, or that of the biome with the entries
    /// of the plugins' rules.
    pub(super) fn list(&self, category: Category, pos: [i32; 3]) -> Option<Cow<'a, [Entry]>> {
        let natural = self.spawning.natural;
        if natural && let Some(list) = self.structure_list(category, pos) {
            return Some(Cow::Borrowed(list));
        }
        let id = self.view.biome(pos)?;
        let data = &self.spawning.data;
        let biome = data.biomes.get(id as usize)?;
        let mut list = biome
            .lists
            .get(category.name())
            .filter(|_| natural)
            .map_or(Cow::Borrowed(&[][..]), |l| Cow::Borrowed(l.as_slice()));
        for entry in plugin::entries(data, self.cycle.rules, category, id) {
            list.to_mut().push(entry);
        }
        Some(list)
    }

    fn structure_list(&self, category: Category, pos: [i32; 3]) -> Option<&'a [Entry]> {
        let starts = self.view.structures_at(ChunkPos::of_block(pos[0], pos[2]));
        let data = &self.spawning.data;
        let on_bricks = category == Category::Monster
            && self.place(pos).below().named("minecraft:nether_bricks");
        let fortress = starts.iter().filter(|_| on_bricks).find_map(|start| {
            let structure = data.structures.get(FORTRESS)?;
            (start.id == FORTRESS && structure.bounds_hold(start, pos))
                .then(|| structure.of(category))?
        });
        let over = fortress.or_else(|| {
            starts.iter().find_map(|start| {
                let structure = data.structures.get(&start.id)?;
                let over = structure.of(category)?;
                structure.covers(over, start, pos).then_some(over)
            })
        });
        over.map(|o| o.list.as_slice())
    }
}
