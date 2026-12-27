//! The listeners of the worlds, filed by where they are, so that a vibration looks only
//! at those near it.

use std::collections::BTreeMap;

use orewyn_shared::world::vibrations::{Ear, Listener};

/// A listener of a plugin: the plugin and its number for it.
pub(super) type Key = (String, u32);

#[derive(Debug, Default)]
pub(super) struct Room {
    /// The listeners in blocks, by the column of chunks that the block is in.
    pub blocks: BTreeMap<(i32, i32), Vec<Key>>,
    /// The listeners in mobs, by the plugin and its number for the mob.
    pub mobs: BTreeMap<(String, u32), Vec<Key>>,
}

#[derive(Debug, Default)]
pub(super) struct Ears {
    /// Every listener, with its world.
    pub all: BTreeMap<Key, (String, Listener)>,
    /// Only the worlds that have a listener.
    pub rooms: BTreeMap<String, Room>,
}

const fn column([x, _, z]: [i32; 3]) -> (i32, i32) {
    (x >> 4, z >> 4)
}

fn take_from<K: Ord>(map: &mut BTreeMap<K, Vec<Key>>, at: &K, key: &Key) {
    if let Some(keys) = map.get_mut(at) {
        keys.retain(|k| k != key);
        if keys.is_empty() {
            map.remove(at);
        }
    }
}

impl Ears {
    pub(super) fn set(&mut self, plugin: String, world: String, listener: Listener) {
        let key = (plugin, listener.id);
        self.remove(&key);
        let room = self.rooms.entry(world.clone()).or_default();
        let keys = match listener.ear {
            Ear::Block(at) => room.blocks.entry(column(at.into())).or_default(),
            Ear::Mob(number) => room.mobs.entry((key.0.clone(), number)).or_default(),
        };
        keys.push(key.clone());
        self.all.insert(key, (world, listener));
    }

    pub(super) fn remove(&mut self, key: &Key) {
        let Some((world, listener)) = self.all.remove(key) else {
            return;
        };
        let Some(room) = self.rooms.get_mut(&world) else {
            return;
        };
        match listener.ear {
            Ear::Block(at) => take_from(&mut room.blocks, &column(at.into()), key),
            Ear::Mob(number) => take_from(&mut room.mobs, &(key.0.clone(), number), key),
        }
        if room.blocks.is_empty() && room.mobs.is_empty() {
            self.rooms.remove(&world);
        }
    }

    /// Takes away the listeners that `gone` names and gives their keys.
    pub(super) fn drop_where(&mut self, gone: impl Fn(&Key, &str) -> bool) -> Vec<Key> {
        let keys: Vec<Key> = self
            .all
            .iter()
            .filter(|(key, (world, _))| gone(key, world))
            .map(|(key, _)| key.clone())
            .collect();
        for key in &keys {
            self.remove(key);
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orewyn_shared::world::BlockPos;

    #[test]
    fn a_world_without_listeners_has_no_room() {
        let mut ears = Ears::default();
        ears.set(
            "a:b".into(),
            "w".into(),
            Listener::block(1, BlockPos::new(-1, 0, 40)),
        );
        ears.set("a:b".into(), "w".into(), Listener::mob(1, 3));
        let room = &ears.rooms["w"];
        assert!(room.blocks.is_empty(), "the number moved to the mob");
        assert_eq!(room.mobs.len(), 1);
        assert_eq!(ears.drop_where(|_, world| world == "w").len(), 1);
        assert!(ears.rooms.is_empty());
    }
}
