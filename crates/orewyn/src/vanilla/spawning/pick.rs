//! Which type the cycle tries at a place.

use std::borrow::Cow;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::SpawnRule;

use super::Category;
use super::cycle::Run;
use super::data::Entry;
use super::plugin;
use super::structures::{FORTRESS, Override, holds};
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
        let bound = i32::try_from(total).unwrap_or(i32::MAX);
        by_weight(&list, self.random.next_int_bounded(bound).unsigned_abs())
    }

    /// The list at `pos`: that of the structure there, or that of the biome, each with the
    /// entries of the plugins' rules that name it.
    pub(super) fn list(&self, category: Category, pos: [i32; 3]) -> Option<Cow<'a, [Entry]>> {
        let natural = self.spawning.natural;
        let data = &self.spawning.data;
        let rules = self.cycle.rules;
        if natural && let Some((structure, over)) = self.structure_list(category, pos) {
            let named = move |rule: &SpawnRule| rule.structures.iter().any(|s| s == structure);
            return Some(with(
                &over.list,
                plugin::entries(data, rules, category, named),
            ));
        }
        let id = self.view.biome(pos)?;
        data.biomes.get(id as usize)?;
        let own = if natural {
            self.spawning.biome_list(id, category)
        } else {
            &[]
        };
        // A structure without a list of its own for the category has the rules that name it
        // within its pieces.
        let inside = if rules.iter().any(|r| !r.structures.is_empty()) {
            self.pieces_at(pos)
        } else {
            Vec::new()
        };
        let wanted = move |rule: &SpawnRule| {
            rule.biomes.iter().any(|b| data.is_biome(id, b))
                || rule.structures.iter().any(|s| inside.contains(s))
        };
        Some(with(own, plugin::entries(data, rules, category, wanted)))
    }

    /// The structures with a piece at `pos`.
    fn pieces_at(&self, pos: [i32; 3]) -> Vec<String> {
        let starts = self.view.structures_at(ChunkPos::of_block(pos[0], pos[2]));
        starts
            .iter()
            .filter(|start| start.pieces.iter().any(|p| holds(p, pos, 0)))
            .map(|start| start.id.clone())
            .collect()
    }

    fn structure_list(&self, category: Category, pos: [i32; 3]) -> Option<(&'a str, &'a Override)> {
        let starts = self.view.structures_at(ChunkPos::of_block(pos[0], pos[2]));
        let structures = self.spawning.structures();
        let on_bricks = category == Category::Monster
            && self.place(pos).below().named("minecraft:nether_bricks");
        let fortress = starts.iter().filter(|_| on_bricks).find_map(|start| {
            let (id, structure) = structures.get_key_value(FORTRESS)?;
            (start.id == FORTRESS && structure.bounds_hold(start, pos))
                .then(|| Some((id.as_str(), structure.of(category)?)))?
        });
        fortress.or_else(|| {
            starts.iter().find_map(|start| {
                let (id, structure) = structures.get_key_value(&start.id)?;
                let over = structure.of(category)?;
                structure
                    .covers(over, start, pos)
                    .then_some((id.as_str(), over))
            })
        })
    }
}

/// The entry of `list` that a draw below the sum of its weights falls on.
pub(super) fn by_weight(list: &[Entry], mut drawn: u32) -> Option<Entry> {
    let found = list.iter().find(|e| {
        let found = drawn < e.weight;
        drawn = drawn.saturating_sub(e.weight);
        found
    });
    found.copied()
}

/// `list` with `more` behind it.
fn with(list: &[Entry], more: impl Iterator<Item = Entry>) -> Cow<'_, [Entry]> {
    let mut out = Cow::Borrowed(list);
    for entry in more {
        out.to_mut().push(entry);
    }
    out
}
