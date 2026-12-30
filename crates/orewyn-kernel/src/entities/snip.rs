//! Shears in the hand cut leashes, and `orewyn:player/shear-entity` as the plugins are asked it.

use super::handwork::SHEARS;
use super::sizes::living_size;
use crate::kernel::boat;
use crate::kernel::entities::leash::Leashing;
use crate::kernel::entity_acts::{Asking, Intent};
use crate::kernel::events::wire::{EntityAct, HitTarget, UNLEASH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, Hand, SoundCategory};
use orewyn_shared::world::physics::Aabb;

/// The box of a leash knot, and of a standing player.
const KNOT: (f64, f64) = (0.375, 0.5);
const PLAYER: (f64, f64) = (0.6, 1.8);

impl State {
    /// Shears in the hand cut the leash of `target` and those that it holds, be it a mob, a
    /// knot or a player. Only names, spawn eggs and a sneaking player who passes leashes on come before it, as in vanilla.
    /// Returns whether there were any.
    pub(super) fn snip(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        if self.mode_of(player) == GameMode::Spectator {
            return false;
        }
        let shears = self.used_item(player, hand, queued);
        let Some((slot, _)) = shears.filter(|(_, item)| item == SHEARS) else {
            return false;
        };
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let (at, width, height) = if let Some(e) = self.entities.all.get(&target) {
            let knot = e.kind.info().is_some_and(|k| k.name == "leash_knot");
            let size = e.kind.info().and_then(|k| living_size(k.name));
            let (width, height) = size.map_or(KNOT, |s| (f64::from(s.0), f64::from(s.1)));
            if e.world() != &world || (size.is_none() && !knot) {
                return false;
            }
            (e.position, width, height)
        } else if let Some((_, number)) = self
            .tracking
            .boat_world(target)
            .filter(|(w, _)| *w == world)
        {
            // A leashed boat.
            let boat = self.chunks.get(&world).and_then(|c| c.boats.get(number));
            let Some(boat) = boat else {
                return false;
            };
            (boat.position, boat::WIDTH, boat::HEIGHT)
        } else {
            let there = self.members.get(&target).is_some_and(|w| *w == world);
            let Some(at) = self.activity.positions.get(&target).filter(|_| there) else {
                return false;
            };
            ([at.x, at.y, at.z], PLAYER.0, PLAYER.1)
        };
        let pos = crate::kernel::drops::block_of(at);
        if !self.use_reaches(player, Aabb::of_entity(at.into(), width, height)) {
            return false;
        }
        let watched = self.watched(UNLEASH);
        let cut = if watched {
            self.ask_cut(player, target, slot)
        } else {
            self.cut_leashes(&world, pos, target, Some(SoundCategory::Player))
        };
        if cut {
            self.swing(player, hand);
            if !watched {
                self.wear_used(player, slot, 1);
            }
        }
        cut
    }

    /// Asks about each leash that the shears would cut. Returns whether there are any.
    fn ask_cut(&mut self, player: EntityId, target: EntityId, slot: usize) -> bool {
        let tied = self.leashes_at(target);
        for (first, (mob, holder)) in tied.iter().enumerate() {
            let change = Leashing {
                mob: *mob,
                from: Some(*holder),
                to: None,
                lead: None,
                // One snip wears them once.
                shears: (first == 0).then_some(slot),
                drops: true,
                sound: Some("snip"),
            };
            self.leash(player, &change);
        }
        !tied.is_empty()
    }

    pub(super) fn asking_shear(
        &mut self,
        player: EntityId,
        target: EntityId,
        slot: usize,
        loot: Vec<ItemStack>,
    ) -> Option<Asking> {
        let world = self.members.get(&player)?.clone();
        let HitTarget::Entity(shorn) = self.target_in(&world, target.0)? else {
            return None;
        };
        let (hand, hotbar) = match slot.checked_sub(36).and_then(|s| u8::try_from(s).ok()) {
            Some(hotbar) if slot != 45 => (Hand::Main, hotbar),
            _ => (Hand::Off, 0),
        };
        let held = self.held_as(player, hand, hotbar);
        let act = EntityAct::Shear {
            player: self.handles.ensure(player),
            target: shorn,
            drops: crate::kernel::entity_acts::totals(&loot),
        };
        Some(Asking {
            player: Some(player),
            world,
            act,
            intent: Intent::Shear { target, held },
            loot,
        })
    }
}
