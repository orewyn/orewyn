//! What the client's entity ID stands for, as plugins learn it.

use crate::kernel::boat::Boats;
use crate::kernel::entities::{kind_size, target_size};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::events::wire::{HitTarget, TargetEntity};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width and height of a standing player.
const PLAYER_NPC: [f64; 2] = [0.6, 1.8];

impl State {
    /// The player or entity that `player` hits or uses, by its kernel ID. `None` for what
    /// is gone or what nobody can hit, such as a falling block.
    pub(crate) fn hit_target(&mut self, player: EntityId, target: u64) -> Option<HitTarget> {
        if let Some(hit) = self.players.values().copied().find(|p| p.0 == target) {
            return Some(HitTarget::Player(self.handles.ensure(hit)));
        }
        let world = self.members.get(&player)?.clone();
        self.target_in(&world, target)
    }

    /// The player or entity of `world` with the kernel ID `target`.
    pub(crate) fn target_in(&mut self, world: &str, target: u64) -> Option<HitTarget> {
        if let Some(hit) = self.players.values().copied().find(|p| p.0 == target) {
            return Some(HitTarget::Player(self.handles.ensure(hit)));
        }
        let id = EntityId(target);
        self.spawned_target(world, id)
            .or_else(|| self.placed_target(world, id))
            .or_else(|| self.cart_target(world, target))
            .or_else(|| self.boat_target(world, target))
            .or_else(|| self.npc_target(world, id))
            .map(HitTarget::Entity)
    }

    pub(crate) fn spawned_target(&self, world: &str, id: EntityId) -> Option<TargetEntity> {
        let e = self.entities.all.get(&id).filter(|e| e.world() == world)?;
        let owner = e.owner.as_ref();
        let kind = e.kind.info()?.name;
        let (width, height) = target_size(kind, e).unwrap_or_default();
        Some(TargetEntity {
            size: [width, height],
            kind: kind.to_owned(),
            plugin: owner.map(|k| k.plugin.clone()).unwrap_or_default(),
            number: owner.map_or(0, |k| k.number),
            uuid: e.uuid.as_u128(),
            position: e.position,
        })
    }

    fn boat_target(&self, world: &str, target: u64) -> Option<TargetEntity> {
        self.boat_entity(world, self.tracking.boat_number(world, target)?)
    }

    /// The boat `number` of `world`, for plugins.
    pub(crate) fn boat_entity(&self, world: &str, number: u64) -> Option<TargetEntity> {
        let boat = self.chunks.get(world)?.boats.get(number)?;
        Some(TargetEntity {
            uuid: Boats::uuid(world, number).as_u128(),
            ..vanilla(boat.kind.id(), boat.position)
        })
    }

    fn cart_target(&self, world: &str, target: u64) -> Option<TargetEntity> {
        self.cart_entity(world, self.tracking.cart_number(world, target)?)
    }

    /// The cart `number` of `world`, for plugins.
    pub(crate) fn cart_entity(&self, world: &str, number: u64) -> Option<TargetEntity> {
        let cart = self.chunks.get(world)?.carts.get(number)?;
        Some(vanilla(cart.kind.id(), cart.position))
    }

    fn npc_target(&self, world: &str, id: EntityId) -> Option<TargetEntity> {
        let (plugin, number, uuid, npc) = self
            .npcs
            .keyed(world)
            .find(|(_, _, uuid, _)| self.tracking.npcs.id(*uuid) == Some(id))?;
        let kind = npc.look.form.kind.and_then(|k| EntityKind(k).info());
        let body = vanilla(kind.map_or("player", |k| k.name), npc.position);
        Some(TargetEntity {
            plugin: plugin.to_owned(),
            number,
            uuid: uuid.as_u128(),
            // An NPC that looks like a player has the box of a standing one.
            size: kind.map_or(PLAYER_NPC, |_| body.size),
            ..body
        })
    }
}

/// An entity that no plugin spawned.
pub(super) fn vanilla(kind: &str, position: [f64; 3]) -> TargetEntity {
    TargetEntity {
        kind: kind.strip_prefix("minecraft:").unwrap_or(kind).to_owned(),
        plugin: String::new(),
        number: 0,
        uuid: 0,
        position,
        size: kind_size(kind).map_or([0.0; 2], <[f64; 2]>::from),
    }
}
