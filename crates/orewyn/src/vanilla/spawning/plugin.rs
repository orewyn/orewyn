//! The rules of plugins: entries of the spawn lists of biomes and structures, and the
//! conditions of a place
//! ([ADR-0559](../../../../../docs/adr/ADR-0559-one-plugin-runs-every-mob.md)).

use orewyn_shared::world::spawning::SpawnRule;

use super::Category;
use super::data::{Data, Entry, strip};
use super::place::Place;

/// The entries that the `wanted` rules of `category` add to a spawn list. A rule whose
/// type the data does not know adds none.
pub(super) fn entries<'a>(
    data: &'a Data,
    rules: &'a [&'a SpawnRule],
    category: Category,
    wanted: impl Fn(&SpawnRule) -> bool + 'a,
) -> impl Iterator<Item = Entry> + 'a {
    rules
        .iter()
        .enumerate()
        .filter(move |(_, rule)| rule.category == category && wanted(rule))
        .filter_map(|(index, rule)| {
            let kind = data.kinds.iter().position(|k| k.name == rule.looks)?;
            Some(Entry {
                kind,
                rule: Some(index),
                weight: rule.weight,
                count: rule.group,
            })
        })
}

/// Whether the place meets the height, light and block conditions of a rule.
pub(super) fn meets(place: &Place<'_>, rule: &SpawnRule) -> bool {
    let within = |(least, most): (u8, u8), light| (least..=most).contains(&light);
    let (sky, block) = place.light();
    let on_block = || {
        let below = place.below();
        let data = &place.spawning.data;
        below
            .name()
            .is_some_and(|name| rule.blocks.iter().any(|b| data.is_block(name, b)))
    };
    (rule.height.0..=rule.height.1).contains(&place.pos[1])
        && within(rule.light, place.raw_light())
        && within(rule.sky_light, sky)
        && within(rule.block_light, block)
        && (rule.blocks.is_empty() || on_block())
}

impl Data {
    /// Whether `biome` is the one that `wanted` names, or is in the tag `#wanted`.
    pub(super) fn is_biome(&self, biome: u32, wanted: &str) -> bool {
        if let Some(tag) = wanted.strip_prefix('#') {
            let members = self.all_biome_tags.get(strip(tag));
            return members.is_some_and(|m| m.contains(&biome));
        }
        let name = self.biome_names.get(biome as usize);
        name.is_some_and(|n| strip(n) == strip(wanted))
    }

    /// Whether the block `name` is the one that `wanted` names, or is in the tag `#wanted`.
    fn is_block(&self, name: &str, wanted: &str) -> bool {
        if let Some(tag) = wanted.strip_prefix('#') {
            let members = self.all_block_tags.get(strip(tag));
            return members.is_some_and(|m| m.contains(name));
        }
        strip(name) == strip(wanted)
    }
}
