//! The rules of plugins, as entries of the spawn lists
//! ([ADR i0728](../../../../../docs/adr/i0728-plugin-mobs-join-the-spawn-cycle.md)).

use orewyn_shared::world::spawning::SpawnRule;

use super::Category;
use super::data::{Data, Entry, strip};

/// The entries that `rules` add to the list of `category` in a biome. A rule whose type the
/// data does not know adds none.
pub(super) fn entries<'a>(
    data: &'a Data,
    rules: &'a [&'a SpawnRule],
    category: Category,
    biome: u32,
) -> impl Iterator<Item = Entry> + 'a {
    let wanted = move |rule: &SpawnRule| {
        rule.category == category && rule.biomes.iter().any(|b| data.is_biome(biome, b))
    };
    rules
        .iter()
        .enumerate()
        .filter(move |(_, rule)| wanted(rule))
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

impl Data {
    /// Whether `biome` is the one that `wanted` names, or is in the tag `#wanted`.
    fn is_biome(&self, biome: u32, wanted: &str) -> bool {
        if let Some(tag) = wanted.strip_prefix('#') {
            let members = self.all_biome_tags.get(strip(tag));
            return members.is_some_and(|m| m.contains(&biome));
        }
        let name = self.biome_names.get(biome as usize);
        name.is_some_and(|n| strip(n) == strip(wanted))
    }
}
