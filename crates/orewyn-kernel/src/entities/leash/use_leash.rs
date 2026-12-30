//! What a player does with a leash: putting it on a mob and taking it back, tying the mobs that
//! they lead to a fence or a knot, and breaking a knot.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use super::{KNOT_HEIGHT, KNOT_LIFT, KNOT_WIDTH, LEAD, Leashing, Moved, Tie};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::events::wire::UNLEASH;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

const SALT: u64 = 0x0000_6b6e_6f74;

impl State {
    /// Returns whether using `target` was about a leash, so that it does nothing else.
    pub(in crate::entities) fn use_leash(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(world) = self.tether(target).map(|t| t.world.into_owned()) else {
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
        let Some(t) = self.tether(target) else {
            return false;
        };
        let (position, holder) = (t.position, t.holder);
        if !self.use_reaches(player, Aabb::of_entity(position.into(), width, height)) {
            return false;
        }
        if holder == Some(player) {
            let drops = self.mode_of(player) != GameMode::Creative;
            self.leash(
                player,
                &Leashing {
                    mob: target,
                    from: holder,
                    to: None,
                    lead: None,
                    shears: None,
                    drops,
                    sound: Some("untied"),
                },
            );
            return true;
        }
        // Nobody takes what another player leads.
        if holder.is_some_and(|h| self.members.contains_key(&h)) {
            return false;
        }
        let lead = self
            .used_item(player, hand, queued)
            .filter(|(_, item)| item == LEAD);
        let Some((slot, _)) = lead else {
            return false;
        };
        let change = Leashing {
            mob: target,
            from: holder,
            to: Some(Tie::Player),
            lead: Some(slot),
            shears: None,
            drops: holder.is_some(),
            sound: Some("tied"),
        };
        self.leash(player, &change) != Moved::No
    }

    /// Ties what the player leads to the knot, or takes over what is tied to it.
    fn use_knot(&mut self, player: EntityId, knot: EntityId, world: &str) {
        let Some(position) = self.entities.all.get(&knot).map(|k| k.position) else {
            return;
        };
        if !self.use_reaches(
            player,
            Aabb::of_entity(position.into(), KNOT_WIDTH, KNOT_HEIGHT),
        ) {
            return;
        }
        let fence = Tie::Fence(crate::kernel::drops::block_of(position));
        let mut moved = self.move_leashes(player, (player, knot), fence);
        if moved == Moved::No && !self.body(player).stance.sneaking {
            moved = self.move_leashes(player, (knot, player), Tie::Player);
        }
        if moved == Moved::Now {
            self.lead_sound(world, position, "tied");
        }
    }

    /// Passes the mobs of one holder to another that is near enough to them.
    fn move_leashes(
        &mut self,
        player: EntityId,
        (from, holder): (EntityId, EntityId),
        to: Tie,
    ) -> Moved {
        let mut moved = Moved::No;
        for mob in self.led_by(from) {
            let (snap, _) = self.leash_limits(mob);
            if self.leash_length(mob, holder).is_some_and(|d| d <= snap) {
                let one = self.leash(player, &tied(mob, from, to));
                if moved != Moved::Now && one != Moved::No {
                    moved = one;
                }
            }
        }
        moved
    }

    /// A player uses the fence at `pos`: what they lead is tied to a knot on it, which is
    /// made if there is none. Returns whether a mob was tied, or is asked about.
    pub(crate) fn tie_to_fence(&mut self, player: EntityId, pos: Pos, hand: Hand) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator
            || !self.is_fence(&world, pos)
            || !self.reaches(player, pos)
        {
            return false;
        }
        let asked: Vec<Moved> = self
            .led_by(player)
            .into_iter()
            .map(|mob| self.leash(player, &tied(mob, player, Tie::Fence(pos))))
            .collect();
        let now = asked.contains(&Moved::Now);
        let taken = now || asked.contains(&Moved::Held);
        if taken {
            self.swing(player, hand);
        }
        if now {
            let knot = self.knot_at(&world, pos);
            let at = knot.and_then(|k| self.entities.all.get(&k).map(|e| e.position));
            self.lead_sound(&world, at.unwrap_or_default(), "tied");
        }
        taken
    }

    /// Ties a mob that was saved tied to the fence at `pos` to a knot there again.
    pub(crate) fn tie_again(&mut self, world: &str, mob: EntityId, pos: Pos) {
        let old = self.knot_at(world, pos);
        if let Some(knot) = old.or_else(|| self.tie_knot(world, pos)) {
            self.set_leash(mob, Some(knot));
        }
    }

    pub(super) fn tie_knot(&mut self, world: &str, pos: Pos) -> Option<EntityId> {
        let kind = EntityKind::by_name("leash_knot")?;
        let [x, y, z] = pos.map(f64::from);
        let id = self.staged.spawn(&mut self.store, world);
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
        let (world, position) = (knot.world().clone(), knot.position);
        if self.mode_of(player) != GameMode::Spectator
            && self.members.get(&player) == Some(&world)
            && self.attack_reaches(
                player,
                Aabb::of_entity(position.into(), KNOT_WIDTH, KNOT_HEIGHT),
            )
        {
            self.untie_knot(player, target, &world, position);
        }
        true
    }

    /// Breaks a knot, or asks about each mob that it holds.
    fn untie_knot(&mut self, player: EntityId, knot: EntityId, world: &str, at: [f64; 3]) {
        let held = self.led_by(knot);
        if held.is_empty() || !self.watched(UNLEASH) {
            self.lead_sound(world, at, "untied");
            self.remove_entity(knot);
            return;
        }
        for mob in held {
            let change = Leashing {
                to: None,
                drops: true,
                sound: Some("untied"),
                ..tied(mob, knot, Tie::Player)
            };
            self.leash(player, &change);
        }
    }
}

/// A change that only passes a leash on.
pub(super) const fn tied(mob: EntityId, from: EntityId, to: Tie) -> Leashing {
    Leashing {
        mob,
        from: Some(from),
        to: Some(to),
        lead: None,
        shears: None,
        drops: false,
        sound: None,
    }
}
