//! The player NPCs that plugins spawn, and who sees them
//! ([ADR 0485](../../../docs/adr/0485-player-npcs.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_model::{Npc, Stance, Tracked};
use uuid::Uuid;

use crate::partition::Position;
use crate::tick::State;
use crate::worlds::NpcKey;

/// What one client knows about the NPCs in its view.
pub(crate) type Shown = BTreeMap<Uuid, Npc>;

/// The NPCs of one world, by plugin and number.
type InWorld = BTreeMap<(String, u32), (Uuid, Npc)>;

/// The NPCs of each world.
#[derive(Debug, Default)]
pub(crate) struct Npcs(BTreeMap<String, InWorld>);

/// The same for the same key on every instance and in every replay. Version 2,
/// which no player has, as other platforms give their NPCs.
fn uuid_of(key: &NpcKey) -> Uuid {
    let owner = format!("{}\0{}", key.plugin, key.world);
    let hash = orewyn_model::hash_bytes(owner.as_bytes());
    let mut bytes = Uuid::from_u64_pair(hash, u64::from(key.number)).into_bytes();
    bytes[6] = 0x20 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    Uuid::from_bytes(bytes)
}

fn stance(npc: &Npc) -> Stance {
    Stance {
        sneaking: npc.sneaking,
        ..Stance::default()
    }
}

impl Npcs {
    pub(crate) fn unload(&mut self, world: &str) {
        self.0.remove(world);
    }

    /// Tells a client at `at` what changed among the NPCs of its world.
    ///
    /// `ponytail:` every viewer checks every NPC of its world; a plugin has at most
    /// `MAX_NPCS`. Upgrade path: entity tracking of 0.3.0.
    pub(crate) fn follow(
        &self,
        shown: &mut Shown,
        world: &str,
        at: &Position,
        range: f64,
        out: &mut Vec<Tracked>,
    ) {
        let visible: BTreeMap<Uuid, &Npc> = self
            .0
            .get(world)
            .into_iter()
            .flat_map(BTreeMap::values)
            .filter(|(_, n)| {
                let (dx, dz) = (n.position[0] - at.x, n.position[2] - at.z);
                dx.mul_add(dx, dz * dz) <= range * range
            })
            .map(|(uuid, n)| (*uuid, n))
            .collect();
        shown.retain(|uuid, old| {
            // A new look leaves view and comes back.
            let stays = visible.get(uuid).is_some_and(|n| n.look == old.look);
            if !stays {
                out.push(Tracked::Despawn(*uuid));
            }
            stays
        });
        for (uuid, npc) in visible {
            let (position, rotation) = (npc.position, npc.rotation);
            match shown.insert(uuid, npc.clone()) {
                None => out.push(Tracked::SpawnNpc {
                    uuid,
                    look: Arc::clone(&npc.look),
                    position,
                    rotation,
                    stance: stance(npc),
                }),
                Some(old) => {
                    if (old.position, old.rotation) != (position, rotation) {
                        out.push(Tracked::Move {
                            uuid,
                            position,
                            rotation,
                            on_ground: true,
                        });
                    }
                    if old.sneaking != npc.sneaking {
                        out.push(Tracked::Stance {
                            uuid,
                            stance: stance(npc),
                        });
                    }
                }
            }
        }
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
        let loaded = self.worlds.row(&key.world).is_some();
        if let Some(npc) = npc.filter(|_| loaded) {
            let uuid = uuid_of(&key);
            let world = self.npcs.0.entry(key.world).or_default();
            world.insert((key.plugin, key.number), (uuid, npc));
        } else {
            if let Some(world) = self.npcs.0.get_mut(&key.world) {
                world.remove(&(key.plugin.clone(), key.number));
            }
            if !loaded {
                self.worlds.forget_npcs(|k| *k == key);
            }
        }
    }
}
