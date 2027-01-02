//! What the mobs of one world see of it, as it stands before any of them chooses.

use orewyn_shared::world::Vec3;
use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::mobs::{
    MOBS_NEAR, MobBatch, MobClick, MobForage, MobItem, MobNear, MobPeer, MobPlayer, MobSense,
    MobSenses,
};

use super::carried::{along_x, color, main_hand, nearest, sheared, variant};
use crate::kernel::combat::Difficulty;
use crate::kernel::entities::Entity;
use crate::kernel::entities::camel;
use crate::kernel::entities::clicked::Clicked;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far a mob of a plugin is told of mobs of other types, unless its type has a longer
/// `follow_range`.
pub(super) const NEAR: f64 = 16.0;

/// What the senses of each mob are made of.
pub(super) struct Around {
    forage: BTreeMap<EntityId, MobForage>,
    players: Vec<MobPlayer>,
    peers: BTreeMap<&'static str, Vec<MobPeer>>,
    owners: BTreeMap<EntityId, Vec3>,
    threats: BTreeMap<EntityId, Vec3>,
    undead: Vec<Vec3>,
    feared: Vec<Vec3>,
    held: BTreeMap<EntityId, Vec3>,
    targets: BTreeMap<EntityId, Vec3>,
    seen: BTreeSet<EntityId>,
    hard: bool,
    /// The living mobs of the world by type, each by where they are along x. Empty unless a
    /// plugin's. A mob is told only of other types, so it skips its own herd in one step.
    living: BTreeMap<&'static str, Vec<MobNear>>,
    /// Who hit each mob of a plugin.
    attackers: BTreeMap<EntityId, u128>,
    /// The loose items that a type of the herd wants, by where they are along x.
    pub(super) loose: Vec<MobItem>,
    /// Who clicked each mob since it last chose.
    clicked: BTreeMap<EntityId, MobClick>,
}

impl Around {
    /// The senses of the mob `id`, if it has a body.
    pub(super) fn senses<'a>(&'a self, id: EntityId, e: &Entity) -> Option<MobSenses<'a>> {
        let body = e.living.as_ref()?;
        Some(MobSenses {
            feet: e.position.into(),
            velocity: e.velocity.into(),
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
            sitting: e.tame.is_some_and(|t| t.sitting) || camel::sits(e),
            owner: self.owners.get(&id).copied(),
            threat: self.threats.get(&id).copied(),
            target: self.targets.get(&id).copied(),
            sees_target: self.seen.contains(&id),
            ignited: e.ignited(),
            feared: &self.feared,
            forage: self.forage.get(&id).copied(),
            breaks_doors: self.hard && e.breaks_doors,
            near: &[],
            hurt_by: None,
            items: &[],
            held: None,
            clicked: None,
            riders: &[],
            pushed: false,
            tamed: e.tame.is_some(),
            attributes: e.attributes,
            parents: e.parents,
            variant: None,
            color: None,
            sheared: false,
            parent_colors: None,
            resting: e.life.age > 0,
            note: None,
            jukebox: None,
        })
    }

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
            riders: Vec::new(),
            pushed: false,
            tamed: s.tamed,
            attributes: s.attributes,
            parents: s.parents,
            variant: variant(e),
            color: color(e),
            sheared: sheared(e),
            parent_colors: e.parent_colors.map(|both| both.map(str::to_owned)),
            number: id.0,
            kind: e.kind.info()?.name.to_owned(),
            seed: e.uuid.as_u64_pair().1,
            feet: s.feet,
            velocity: s.velocity,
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
            near: Vec::new(),
            hurt_by: self.attackers.get(&id).copied(),
            items: Vec::new(),
            held: main_hand(e),
            clicked: self.clicked.get(&id).cloned(),
            resting: s.resting,
            note: None,
            jukebox: None,
        })
    }

    /// The mobs of other types within `range` of `feet`, the nearest first.
    pub(super) fn near(&self, feet: [f64; 3], kind: &str, range: f64) -> Vec<MobNear> {
        let others = self.living.iter().filter(|(of, _)| **of != kind);
        let others = others.flat_map(|(_, all)| along_x(all, |m| m.feet.x, feet[0], range));
        nearest(
            others.map(|m| (m.feet.into(), m.id, m)),
            feet,
            range,
            MOBS_NEAR,
        )
    }
}

impl State {
    /// Gathers what the mobs `ids` of `world` see.
    pub(super) fn around_mobs(
        &mut self,
        world: &str,
        ids: &[EntityId],
        clicks: &BTreeMap<EntityId, Clicked>,
    ) -> Around {
        let forage = self.foraging(world, ids);
        let players = self.noticed(world);
        let owners = self.owners_in_sight(ids, &players);
        let targets = self.targets_in_sight(ids, &players);
        let held = ids
            .iter()
            .filter_map(|&id| {
                let e = self.entities.all.get(&id)?;
                Some((id, self.holder_feet(e.leash?, world)?.into()))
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
            living: self.living_mobs(world),
            attackers: self.attackers(world, ids),
            loose: self.wanted_items(world, ids),
            clicked: self.clicked_by(ids, clicks),
            players,
        }
    }

    /// The living mobs of a world whose plugin chooses targets, by where they are along x.
    fn living_mobs(&self, world: &str) -> BTreeMap<&'static str, Vec<MobNear>> {
        let mut living: BTreeMap<&str, Vec<MobNear>> = BTreeMap::new();
        if !self.chooses_targets(world) {
            return living;
        }
        let here = self.entities.all.of(world).map(|(_, e)| e);
        for e in here.filter(|e| e.living.is_some() && !e.wounds.is_dying()) {
            if let Some(kind) = e.kind.info() {
                living.entry(kind.name).or_default().push(MobNear {
                    id: e.uuid.as_u128(),
                    kind: kind.name.to_owned(),
                    feet: e.position.into(),
                    in_love: e.life.love > 0,
                });
            }
        }
        for of_type in living.values_mut() {
            of_type.sort_by(|a, b| a.feet.x.total_cmp(&b.feet.x));
        }
        living
    }

    /// Who hit each mob of `ids`, where a plugin chooses targets.
    fn attackers(&self, world: &str, ids: &[EntityId]) -> BTreeMap<EntityId, u128> {
        if !self.chooses_targets(world) {
            return BTreeMap::new();
        }
        ids.iter()
            .filter_map(|&id| {
                let by = self.entities.all.get(&id)?.wounds.attacker()?;
                let uuid = self.uuid_of(by);
                let uuid = uuid.or_else(|| self.entities.all.get(&by).map(|e| e.uuid))?;
                Some((id, uuid.as_u128()))
            })
            .collect()
    }
}
