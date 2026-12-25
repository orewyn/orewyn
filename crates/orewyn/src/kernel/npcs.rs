//! The player NPCs that plugins spawn, and who sees them
//! ([ADR 0485](../../../docs/adr/0485-player-npcs.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::Npc;
use uuid::Uuid;

use crate::kernel::tick::State;
use crate::kernel::worlds::{NpcChange, NpcKey};

/// The NPCs of one world, by plugin and number.
type InWorld = BTreeMap<(String, u32), (Uuid, Npc)>;

/// The NPCs of each world.
#[derive(Debug, Default)]
pub(crate) struct Npcs(BTreeMap<String, InWorld>);

/// The same for the same key on every instance and in every replay. Version 2,
/// which no player has, as other platforms give their NPCs.
fn uuid_of(key: &NpcKey) -> Uuid {
    let owner = format!("{}\0{}", key.plugin, key.world);
    let hash = crate::model::hash_bytes(owner.as_bytes());
    let mut bytes = Uuid::from_u64_pair(hash, u64::from(key.number)).into_bytes();
    bytes[6] = 0x20 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    Uuid::from_bytes(bytes)
}

impl Npcs {
    pub(crate) fn unload(&mut self, world: &str) {
        self.0.remove(world);
    }

    /// The UUID of a plugin's NPC in a world.
    pub(crate) fn uuid(&self, world: &str, plugin: &str, number: u32) -> Option<Uuid> {
        let key = (plugin.to_owned(), number);
        self.0.get(world)?.get(&key).map(|(uuid, _)| *uuid)
    }

    /// An NPC by its UUID, with its world.
    pub(crate) fn find(&self, uuid: Uuid) -> Option<(&str, &Npc)> {
        self.0.iter().find_map(|(world, npcs)| {
            let found = npcs.values().find(|(id, _)| *id == uuid)?;
            Some((world.as_str(), &found.1))
        })
    }

    /// The NPCs of a world with their plugin, its number for them and their UUID.
    pub(crate) fn keyed(&self, world: &str) -> impl Iterator<Item = (&str, u32, Uuid, &Npc)> {
        let npcs = self.0.get(world).into_iter().flatten();
        npcs.map(|((plugin, number), (uuid, npc))| (plugin.as_str(), *number, *uuid, npc))
    }

    /// The NPCs of a world with their UUIDs.
    pub(crate) fn of(&self, world: &str) -> impl Iterator<Item = &(Uuid, Npc)> {
        self.0.get(world).into_iter().flat_map(BTreeMap::values)
    }
}

impl State {
    /// Takes away every NPC of a plugin that stops running.
    pub(crate) fn drop_npcs(&mut self, plugin: &str) {
        for npcs in self.npcs.0.values_mut() {
            npcs.retain(|(p, _), _| p != plugin);
        }
        self.worlds.forget_npcs(|k| k.plugin == plugin);
    }

    /// Applies one spawn or removal that a plugin asked for.
    pub(crate) fn apply_npc(&mut self, key: NpcKey, npc: Option<Npc>) {
        if !self.plugin_runs(&key.plugin) {
            return;
        }
        let loaded = self.worlds.row(&key.world).is_some();
        if let Some(mut npc) = npc.filter(|_| loaded) {
            let uuid = uuid_of(&key);
            let world = self.npcs.0.entry(key.world).or_default();
            let slot = (key.plugin, key.number);
            // A spawn of a number that is there changes its place and profile only.
            if let Some((_, old)) = world.get(&slot) {
                npc.equipment.clone_from(&old.equipment);
                let look = Arc::make_mut(&mut npc.look);
                look.name_shown = old.look.name_shown;
                look.viewer_skin = old.look.viewer_skin;
            }
            world.insert(slot, (uuid, npc));
        } else {
            if let Some(world) = self.npcs.0.get_mut(&key.world) {
                world.remove(&(key.plugin.clone(), key.number));
            }
            if !loaded {
                self.worlds.forget_npcs(|k| *k == key);
            }
        }
    }

    /// Applies one change that a plugin asked for.
    pub(crate) fn change_npc(&mut self, key: &NpcKey, change: NpcChange) {
        let slot = (key.plugin.clone(), key.number);
        let world = self.npcs.0.get_mut(&key.world);
        let Some((_, npc)) = world.and_then(|w| w.get_mut(&slot)) else {
            return;
        };
        match change {
            NpcChange::Equip(slots) => npc.equipment = slots,
            NpcChange::NameShown(shown) => Arc::make_mut(&mut npc.look).name_shown = shown,
            NpcChange::ViewerSkin(on) => Arc::make_mut(&mut npc.look).viewer_skin = on,
            NpcChange::Gesture(gesture) => self.tracking.npcs.gesture(key.clone(), gesture),
        }
    }
}
