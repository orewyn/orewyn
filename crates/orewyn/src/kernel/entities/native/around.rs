//! What the mobs of one world see of it, as it stands before any of them chooses.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::mobs::{MobBatch, MobForage, MobPeer, MobPlayer, MobSense, MobSenses};

use super::IGNITED;
use crate::kernel::combat::Difficulty;
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

/// What the senses of each mob are made of.
pub(super) struct Around {
    forage: BTreeMap<EntityId, MobForage>,
    players: Vec<MobPlayer>,
    peers: BTreeMap<&'static str, Vec<MobPeer>>,
    owners: BTreeMap<EntityId, [f64; 3]>,
    threats: BTreeMap<EntityId, [f64; 3]>,
    undead: Vec<[f64; 3]>,
    feared: Vec<[f64; 3]>,
    held: BTreeMap<EntityId, [f64; 3]>,
    targets: BTreeMap<EntityId, [f64; 3]>,
    seen: BTreeSet<EntityId>,
    hard: bool,
}

impl Around {
    /// The senses of the mob `id`, if it has a body.
    pub(super) fn senses<'a>(&'a self, id: EntityId, e: &Entity) -> Option<MobSenses<'a>> {
        let body = e.living.as_ref()?;
        Some(MobSenses {
            feet: e.position,
            yaw: e.rotation[0],
            size: [body.build.width, body.build.heights[0], body.build.eyes[0]],
            on_ground: e.on_ground,
            players: &self.players,
            id: e.uuid.as_u128(),
            baby: e.life.is_baby(),
            in_love: e.life.love > 0,
            peers: e
                .kind
                .info()
                .and_then(|k| self.peers.get(k.name))
                .map_or(&[], Vec::as_slice),
            leash: self.held.get(&id).copied(),
            hurt: e.wounds.panics(),
            attacked: e.wounds.was_attacked(),
            curled: e.is_curled(),
            undead: &self.undead,
            sitting: e.tame.is_some_and(|t| t.sitting),
            owner: self.owners.get(&id).copied(),
            threat: self.threats.get(&id).copied(),
            target: self.targets.get(&id).copied(),
            sees_target: self.seen.contains(&id),
            ignited: e.metadata.contains(&(IGNITED, MetadataValue::Bool(true))),
            feared: &self.feared,
            forage: self.forage.get(&id).copied(),
            breaks_doors: self.hard && e.breaks_doors,
        })
    }
}

impl Around {
    /// What the mobs of a world sense in common, as a batch with no mob yet.
    pub(super) fn shared(&self) -> MobBatch {
        let peers = self.peers.iter();
        MobBatch {
            players: self.players.clone(),
            peers: peers
                .map(|(&kind, p)| (kind.to_owned(), p.clone()))
                .collect(),
            undead: self.undead.clone(),
            feared: self.feared.clone(),
            mobs: Vec::new(),
        }
    }

    /// The senses of the mob `id` in the form that crosses to a plugin.
    pub(super) fn sense(&self, id: EntityId, e: &Entity) -> Option<MobSense> {
        let s = self.senses(id, e)?;
        Some(MobSense {
            number: id.0,
            kind: e.kind.info()?.name.to_owned(),
            seed: e.uuid.as_u64_pair().1,
            feet: s.feet,
            yaw: s.yaw,
            size: s.size,
            on_ground: s.on_ground,
            id: s.id,
            baby: s.baby,
            in_love: s.in_love,
            leash: s.leash,
            hurt: s.hurt,
            attacked: s.attacked,
            curled: s.curled,
            sitting: s.sitting,
            owner: s.owner,
            threat: s.threat,
            target: s.target,
            sees_target: s.sees_target,
            ignited: s.ignited,
            forage: s.forage,
            breaks_doors: s.breaks_doors,
        })
    }
}

impl State {
    /// Gathers what the mobs `ids` of `world` see.
    pub(super) fn around_mobs(&mut self, world: &str, ids: &[EntityId]) -> Around {
        let forage = self.foraging(world, ids);
        let players = self.noticed(world);
        let owners = self.owners_in_sight(ids, &players);
        let targets = self.targets_in_sight(ids, &players);
        let held = ids
            .iter()
            .filter_map(|&id| {
                let e = self.entities.all.get(&id)?;
                Some((id, self.holder_feet(e.leash?, world)?))
            })
            .collect();
        Around {
            forage,
            peers: self.peers_of(ids),
            owners,
            threats: self.threats(ids),
            undead: self.undead(world),
            feared: self.cats(world),
            held,
            targets,
            seen: self.seen_by_swellers(ids),
            hard: self.difficulty_of(world) == Difficulty::Hard,
            players,
        }
    }

    /// The mobs of `ids` by kind, as the others of a kind see them.
    fn peers_of(&self, ids: &[EntityId]) -> BTreeMap<&'static str, Vec<MobPeer>> {
        let mut peers: BTreeMap<&str, Vec<MobPeer>> = BTreeMap::new();
        for e in ids.iter().filter_map(|id| self.entities.all.get(id)) {
            if let Some(kind) = e.kind.info() {
                peers.entry(kind.name).or_default().push(MobPeer {
                    id: e.uuid.as_u128(),
                    feet: e.position,
                    baby: e.life.is_baby(),
                    in_love: e.life.love > 0,
                });
            }
        }
        peers
    }
}
