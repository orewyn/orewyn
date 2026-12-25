//! The settings of a spawner's block entity, as `BaseSpawner` of 26.4.1 reads and writes them.
//!
//! `ponytail:` of the spawn data, `equipment` is kept and not worn. Upgrade path: with the
//! equipment of mobs.

use super::{VanillaContainers, decode, int};
use crate::model::item::{SpawnEntry, SpawnerFormat, SpawnerSettings};
use crate::wire::{Encode, Nbt, NbtCompound};

const DELAY: &str = "Delay";
const NEXT: &str = "SpawnData";
const POTENTIALS: &str = "SpawnPotentials";
const ENTITY: &str = "entity";
const ID: &str = "id";

fn encoded(c: &NbtCompound) -> Vec<u8> {
    let mut out = Vec::new();
    c.encode(&mut out);
    out
}

fn number(c: &NbtCompound, key: &str, default: i32) -> i32 {
    let value = int(c.get(key)).and_then(|v| i32::try_from(v).ok());
    value.unwrap_or(default)
}

/// A light limit of `custom_spawn_rules`: an inclusive range, or one level.
fn limit(rules: &NbtCompound, key: &str) -> (u8, u8) {
    let level = |v: Option<i64>, or: u8| v.and_then(|v| u8::try_from(v).ok()).unwrap_or(or);
    match rules.get(key) {
        Some(Nbt::Compound(range)) => (
            level(int(range.get("min_inclusive")), 0),
            level(int(range.get("max_inclusive")), 15),
        ),
        Some(Nbt::List(list)) => {
            let at = |i: usize| int(list.items().get(i));
            (level(at(0), 0), level(at(1), 15))
        }
        one => {
            let value = int(one);
            (level(value, 0), level(value, 15))
        }
    }
}

fn entry(data: &NbtCompound) -> SpawnEntry {
    let entity = data.get(ENTITY).and_then(Nbt::as_compound);
    let kind = match entity.and_then(|e| e.get(ID)) {
        Some(Nbt::String(id)) if id.contains(':') => Some(id.clone()),
        Some(Nbt::String(id)) => Some(format!("minecraft:{id}")),
        _ => None,
    };
    let rules = data.get("custom_spawn_rules").and_then(Nbt::as_compound);
    SpawnEntry {
        kind,
        light: rules.map(|r| ["block_light_limit", "sky_light_limit"].map(|k| limit(r, k))),
        entity: entity
            .filter(|e| e.iter().any(|(k, _)| k != ID))
            .map(encoded),
        data: encoded(data),
    }
}

impl SpawnerFormat for VanillaContainers {
    fn spawner(&self, nbt: &[u8]) -> SpawnerSettings {
        let c = decode(nbt);
        let potentials = match c.get(POTENTIALS) {
            Some(Nbt::List(list)) => list
                .items()
                .iter()
                .filter_map(|p| {
                    let p = p.as_compound()?;
                    let data = p.get("data")?.as_compound()?;
                    let weight = u32::try_from(number(p, "weight", 1)).ok()?;
                    Some((weight, entry(data)))
                })
                .collect(),
            _ => Vec::new(),
        };
        SpawnerSettings {
            delay: number(&c, DELAY, 20),
            min_delay: number(&c, "MinSpawnDelay", 200),
            max_delay: number(&c, "MaxSpawnDelay", 800),
            count: number(&c, "SpawnCount", 4),
            max_nearby: number(&c, "MaxNearbyEntities", 6),
            player_range: number(&c, "RequiredPlayerRange", 16),
            range: number(&c, "SpawnRange", 4),
            next: c.get(NEXT).and_then(Nbt::as_compound).map(entry),
            potentials,
        }
    }

    fn with_spawn(&self, nbt: &[u8], delay: i32, next: Option<&SpawnEntry>) -> Vec<u8> {
        let mut c = decode(nbt);
        let delay = i16::try_from(delay).unwrap_or(i16::MAX);
        c.insert(DELAY, Nbt::Short(delay));
        if let Some(next) = next {
            c.insert(NEXT, Nbt::Compound(decode(&next.data)));
        }
        encoded(&c)
    }

    fn with_spawner_mob(&self, nbt: &[u8], kind: &str) -> Vec<u8> {
        let mut c = decode(nbt);
        let part = |of: &NbtCompound, key: &str| {
            let found = of.get(key).and_then(Nbt::as_compound);
            found.cloned().unwrap_or_default()
        };
        let mut data = part(&c, NEXT);
        let mut entity = part(&data, ENTITY);
        entity.insert(ID, Nbt::String(kind.to_owned()));
        data.insert(ENTITY, Nbt::Compound(entity));
        c.insert(NEXT, Nbt::Compound(data));
        encoded(&c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_spawner_has_vanillas_defaults() {
        let read = VanillaContainers.spawner(&[]);
        let numbers = [read.delay, read.min_delay, read.max_delay, read.count];
        assert_eq!(numbers, [20, 200, 800, 4]);
        assert_eq!([read.max_nearby, read.player_range, read.range], [6, 16, 4]);
        assert_eq!(read.next, None);
    }

    #[test]
    fn a_spawn_egg_names_the_next_mob_and_the_delay_is_saved() {
        let format = VanillaContainers;
        let named = format.with_spawner_mob(&[], "minecraft:cow");
        let read = format.spawner(&format.with_spawn(&named, 300, None));
        let next = read.next.expect("a spawn");
        assert_eq!(next.kind.as_deref(), Some("minecraft:cow"));
        assert_eq!((next.entity, next.light), (None, None));
        assert_eq!(read.delay, 300);
    }
}
