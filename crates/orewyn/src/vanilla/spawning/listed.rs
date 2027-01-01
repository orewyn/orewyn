//! The spawn lists of the biomes and structures: those of the data, or those of the plugin
//! that runs the mobs of the world
//! ([ADR-0664](../../../../../docs/adr/ADR-0664-the-provider-of-mobs-lists-what-spawns.md)).

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use orewyn_shared::world::mobs::{ListedMob, NativeMobs, SpawnList, SpawnPlace};

use super::data::{Data, Entry, strip};
use super::structures::{Override, Structure};
use super::{Category, VanillaSpawning};

/// The lists of a plugin, by the numbers of the data.
#[derive(Default)]
pub(super) struct Lists {
    /// By biome ID, then category.
    biomes: Vec<BTreeMap<&'static str, Vec<Entry>>>,
    structures: BTreeMap<String, Structure>,
}

/// Where the lists of a plugin come from, and the lists once it has said them.
pub(super) struct Listed {
    mobs: Arc<dyn NativeMobs>,
    lists: OnceLock<Lists>,
}

impl Listed {
    pub(super) fn new(mobs: Arc<dyn NativeMobs>) -> Self {
        Self {
            mobs,
            lists: OnceLock::new(),
        }
    }

    /// `None` until the plugin has loaded.
    fn get(&self, data: &Data) -> Option<&Lists> {
        if let Some(lists) = self.lists.get() {
            return Some(lists);
        }
        let said = self.mobs.spawns()?;
        Some(self.lists.get_or_init(|| Lists::new(data, said)))
    }
}

/// The type of an entry that only holds its share of a list. No type of the data has this
/// number, so the draw can fall on it and nothing spawns.
const NOTHING: usize = usize::MAX;

/// The entries of the types that the data knows, and of the empty type; another type spawns
/// nothing.
fn entries<'a>(
    kind_of: impl Fn(&str) -> Option<usize> + 'a,
    mobs: &'a [ListedMob],
) -> impl Iterator<Item = Entry> + 'a {
    mobs.iter().filter_map(move |mob| {
        let kind = if mob.kind.is_empty() {
            NOTHING
        } else {
            kind_of(strip(&mob.kind))?
        };
        Some(Entry {
            kind,
            rule: None,
            weight: mob.weight,
            count: mob.group,
        })
    })
}

impl Lists {
    pub(super) fn new(data: &Data, said: &[SpawnList]) -> Self {
        let mut lists = Self {
            biomes: vec![BTreeMap::new(); data.biomes.len()],
            structures: BTreeMap::new(),
        };
        let kind_of = |name: &str| data.kinds.iter().position(|k| k.name == name);
        for list in said {
            let category = list.category.name();
            match &list.place {
                SpawnPlace::Biome(wanted) => {
                    for (id, biome) in (0..).zip(&mut lists.biomes) {
                        if data.is_biome(id, wanted) {
                            let into = biome.entry(category).or_default();
                            into.extend(entries(kind_of, &list.mobs));
                        }
                    }
                }
                SpawnPlace::Structure { id, within_pieces } => {
                    // How far a structure reaches is its own, whoever lists its mobs.
                    let reach = data.structures.get(id).map_or(0, |s| s.reach);
                    let structure =
                        lists
                            .structures
                            .entry(id.clone())
                            .or_insert_with(|| Structure {
                                reach,
                                categories: BTreeMap::new(),
                            });
                    let over = structure
                        .categories
                        .entry(category)
                        .or_insert_with(|| Override {
                            piece: *within_pieces,
                            list: Vec::new(),
                        });
                    over.list.extend(entries(kind_of, &list.mobs));
                }
            }
        }
        lists
    }
}

impl VanillaSpawning {
    /// The list of a biome for one category, before the rules of plugins.
    pub(super) fn biome_list(&self, id: u32, category: Category) -> &[Entry] {
        let by_category = match &self.listed {
            Some(listed) => listed
                .get(&self.data)
                .and_then(|l| l.biomes.get(id as usize)),
            None => self.data.biomes.get(id as usize).map(|b| &b.lists),
        };
        by_category
            .and_then(|lists| lists.get(category.name()))
            .map_or(&[], Vec::as_slice)
    }

    /// The structures whose lists replace those of their biomes, by name.
    pub(super) fn structures(&self) -> &BTreeMap<String, Structure> {
        static NONE: BTreeMap<String, Structure> = BTreeMap::new();
        match &self.listed {
            Some(listed) => listed.get(&self.data).map_or(&NONE, |l| &l.structures),
            None => &self.data.structures,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::pick::by_weight;
    use super::*;

    #[test]
    fn a_listed_mob_of_no_type_keeps_its_share_and_spawns_nothing() {
        let listed = |kind: &str, weight| ListedMob {
            kind: kind.to_owned(),
            weight,
            group: (4, 4),
        };
        let mobs = [
            listed("minecraft:husk", 2),
            listed("", 3),
            listed("unknown", 5),
            listed("husk", 1),
        ];
        let husk = |name: &str| (name == "husk").then_some(7);
        let list: Vec<Entry> = entries(husk, &mobs).collect();
        // Every draw below the sum of the weights: the empty type has three of the six.
        let drawn: Vec<_> = (0..=6)
            .map(|draw| by_weight(&list, draw).map(|entry| entry.kind))
            .collect();
        let (husk, nothing) = (Some(7), Some(NOTHING));
        assert_eq!(drawn, [husk, husk, nothing, nothing, nothing, husk, None]);
    }
}
