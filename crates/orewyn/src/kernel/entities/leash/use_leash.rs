//! What a player does with a leash: putting it on a mob and taking it back, tying the mobs
//! that they lead to a fence or a knot, and breaking a knot (`Entity.interact`, `LeadItem` and
//! `LeashFenceKnotEntity.interact`).

use orewyn_shared::world::behaviour::Pos;
use uuid::Uuid;

use super::{KNOT_HEIGHT, KNOT_LIFT, KNOT_WIDTH, LEAD, SNAP};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand};

const SALT: u64 = 0x0000_6b6e_6f74;

impl State {
    /// Returns whether using `target` was about a leash, so that it does nothing else.
    pub(in crate::kernel::entities) fn use_leash(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(world) = self.entities.all.get(&target).map(|e| e.world.clone()) else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator || self.members.get(&player) != Some(&world)
        {
            return false;
        }
        if self.entities.knots.contains(&target) {
            self.use_knot(player, target, &world);
            return true;
        }
        let Some((width, height)) = self.leashable(target) else {
            return false;
        };
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        let (position, holder) = (e.position, e.leash);
        if !self.reaches_box(player, position, width, height) {
            return false;
        }
        if holder == Some(player) {
            self.set_leash(target, None);
            if self.mode_of(player) != GameMode::Creative {
                self.drop_lead(target);
            }
            self.lead_sound(&world, position, "untied");
            return true;
        }
        // Nobody takes what another player leads.
        if holder.is_some_and(|h| !self.entities.knots.contains(&h)) {
            return false;
        }
        self.sync_held(player);
        let selected = queued.unwrap_or_else(|| self.inventory(player).selected);
        let slot = match hand {
            Hand::Main => 36 + usize::from(selected),
            Hand::Off => 45,
        };
        let held = self.inventory(player).own.get(slot);
        let lead = held
            .and_then(Option::as_ref)
            .is_some_and(|s| *s.kind.name == *LEAD);
        if !lead || self.leash_length(target, player).is_none_or(|d| d > SNAP) {
            return false;
        }
        if holder.is_some() {
            self.drop_lead(target);
        }
        self.set_leash(target, Some(player));
        self.count(player, StatType::Used, LEAD, 1);
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, LEAD);
        }
        self.lead_sound(&world, position, "tied");
        true
    }

    /// Ties what the player leads to the knot, or takes over what is tied to it.
    fn use_knot(&mut self, player: EntityId, knot: EntityId, world: &str) {
        let Some(position) = self.entities.all.get(&knot).map(|k| k.position) else {
            return;
        };
        if !self.reaches_box(player, position, KNOT_WIDTH, KNOT_HEIGHT) {
            return;
        }
        let mut moved = self.move_leashes(player, knot);
        if !moved && !self.body(player).stance.sneaking {
            moved = self.move_leashes(knot, player);
        }
        if moved {
            self.lead_sound(world, position, "tied");
        }
    }

    /// Passes the mobs of one holder to another that is near enough to them.
    fn move_leashes(&mut self, from: EntityId, to: EntityId) -> bool {
        let mut moved = false;
        for mob in self.led_by(from) {
            if self.leash_length(mob, to).is_some_and(|d| d <= SNAP) {
                self.set_leash(mob, Some(to));
                moved = true;
            }
        }
        moved
    }

    /// A player uses the fence at `pos`: what they lead is tied to a knot on it, which is
    /// made if there is none. Returns whether a mob was tied.
    pub(crate) fn tie_to_fence(&mut self, player: EntityId, pos: Pos, hand: Hand) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator
            || !self.is_fence(&world, pos)
            || !self.reaches(player, pos)
            || self.led_by(player).is_empty()
        {
            return false;
        }
        let old = self.knot_at(&world, pos);
        let Some(knot) = old.or_else(|| self.tie_knot(&world, pos)) else {
            return false;
        };
        let tied = self.move_leashes(player, knot);
        if tied {
            self.swing(player, hand);
            let at = self.entities.all.get(&knot).map(|k| k.position);
            self.lead_sound(&world, at.unwrap_or_default(), "tied");
        } else if old.is_none() {
            self.entities.knots.remove(&knot);
            self.remove_entity(knot);
        }
        tied
    }

    /// Ties a mob that was saved tied to the fence at `pos` to a knot there again.
    pub(in crate::kernel::entities) fn tie_again(&mut self, world: &str, mob: EntityId, pos: Pos) {
        let old = self.knot_at(world, pos);
        if let Some(knot) = old.or_else(|| self.tie_knot(world, pos)) {
            self.set_leash(mob, Some(knot));
        }
    }

    fn tie_knot(&mut self, world: &str, pos: Pos) -> Option<EntityId> {
        let kind = EntityKind::by_name("leash_knot")?;
        let [x, y, z] = pos.map(f64::from);
        let id = self.store.spawn();
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, id.0 ^ self.tick.rotate_left(32));
        let position = [x + 0.5, y + KNOT_LIFT, z + 0.5];
        let knot = Entity::new(world.to_owned(), uuid, kind, position);
        self.entities.add(id, knot);
        self.entities.knots.insert(id);
        self.raise_entity(SPAWNED, id);
        Some(id)
    }

    /// The attack packet on a knot, which breaks it. Returns whether `target` is a knot.
    pub(crate) fn attack_knot(&mut self, player: EntityId, target: EntityId) -> bool {
        if !self.entities.knots.contains(&target) {
            return false;
        }
        let Some(knot) = self.entities.all.get(&target) else {
            return true;
        };
        let (world, position) = (knot.world.clone(), knot.position);
        if self.mode_of(player) != GameMode::Spectator
            && self.members.get(&player) == Some(&world)
            && self.reaches_box(player, position, KNOT_WIDTH, KNOT_HEIGHT)
        {
            self.lead_sound(&world, position, "untied");
            self.remove_entity(target);
        }
        true
    }
}
