//! A spear that is held up: what its point meets takes damage by the speed of both towards
//! each other, is knocked back and thrown off what it rides, as vanilla's `KineticWeapon`.

use std::collections::BTreeMap;

use super::along::{look, towards};
use super::motion::Seen;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{Kinetic, KineticCondition};
use crate::model::{CombatCommand, Deed, GameMode, Hand, PlayerCommand, SoundCategory};

/// The ticks before a charge meets the same one again.
const CONTACT: u64 = 10;
/// Speeds are in blocks a second.
const TICKS: f64 = 20.0;
/// The entity event by which clients play the hit of a charge.
const HIT: i8 = 2;

/// A spear that a player holds up.
#[derive(Debug)]
pub(super) struct Charge {
    pub(super) hand: Hand,
    hotbar: u8,
    pub(super) item: String,
    since: u64,
    /// The tick at which each one was last met.
    met: BTreeMap<EntityId, u64>,
    seen: Seen,
}

/// What a charge does to the one that it meets.
pub(super) struct Contact {
    pub(super) damage: Option<f32>,
    pub(super) knockback: bool,
    pub(super) dismount: bool,
}

impl State {
    /// The player uses the item in a hand. Returns whether it is one that charges.
    pub(crate) fn start_charge(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> bool {
        let Some(stack) = self.held_in(player, hand, hotbar) else {
            return false;
        };
        let Some(kinetic) = &stack.kind.kinetic else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator || self.charge_hand(player).is_some() {
            return true;
        }
        let seen = self.places_around(player);
        self.fighter(player).spear.charge = Some(Charge {
            hand,
            hotbar,
            item: stack.kind.name.clone(),
            since: self.tick,
            met: BTreeMap::new(),
            seen,
        });
        let at = self.activity.positions.get(&player).copied();
        let world = self.members.get(&player).cloned();
        if let (Some(at), Some(world), Some(sound)) = (at, world, &kinetic.sound) {
            let category = SoundCategory::Player;
            self.sound_near_but(
                Some(player),
                &world,
                at.block(),
                sound,
                category,
                (1.0, 1.0),
            );
        }
        true
    }

    /// The hand of the spear that the player holds up and still holds.
    pub(crate) fn charge_hand(&self, player: EntityId) -> Option<Hand> {
        let charge = self.melee.fighters.get(&player)?.spear.charge.as_ref()?;
        let held = self.still_held(player, charge.hand, charge.hotbar);
        held.is_some_and(|item| item == charge.item)
            .then_some(charge.hand)
    }

    /// The player lowers its spear.
    pub(crate) fn end_charge(&mut self, player: EntityId) {
        self.fighter(player).spear.charge = None;
    }

    /// One tick of every spear that is held up.
    pub(crate) fn tick_charges(&mut self) {
        let charging: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| {
                let fighter = self.melee.fighters.get(p);
                fighter.is_some_and(|f| f.spear.charge.is_some())
            })
            .collect();
        for player in charging {
            let over = self.deaths.is_dead(player)
                || self.mode_of(player) == GameMode::Spectator
                || self.charge_hand(player).is_none();
            let charge = self.fighter(player).spear.charge.take();
            if let Some(mut charge) = charge.filter(|_| !over) {
                self.charge_tick(player, &mut charge);
                self.fighter(player).spear.charge = Some(charge);
            }
        }
    }

    fn charge_tick(&mut self, player: EntityId, charge: &mut Charge) {
        let stack = self.held_in(player, charge.hand, charge.hotbar);
        let kinetic = stack.and_then(|s| s.kind.kinetic.clone());
        let used = self.tick.saturating_sub(charge.since);
        // Past its last condition a spear does nothing more, however long it stays up.
        if kinetic.as_ref().is_some_and(|k| used > lasts(k)) {
            charge.seen.clear();
            return;
        }
        let ticks = kinetic
            .as_ref()
            .and_then(|k| used.checked_sub(u64::from(k.delay)));
        if let (Some(kinetic), Some(ticks), Some((at, ..))) = (kinetic, ticks, self.box_of(player))
        {
            let look = look(at);
            let way = self.way_of(player, &charge.seen);
            let speed = towards(look, way) * TICKS;
            let mut affected = false;
            for target in self.along(player, look, way) {
                let tick = self.tick;
                if charge.met.get(&target).is_some_and(|t| tick - t < CONTACT) {
                    continue;
                }
                charge.met.insert(target, tick);
                let theirs = towards(look, self.way_of(target, &charge.seen)) * TICKS;
                let relative = (speed - theirs).max(0.0);
                if let Some(contact) = self.contact(player, &kinetic, ticks, (speed, relative)) {
                    affected |= self.pierce(player, target, charge, &contact);
                }
            }
            if affected && let Some(world) = self.members.get(&player).cloned() {
                self.tracking.status(world, player, HIT);
                let own = CombatCommand::Status(HIT);
                self.send_command(player, PlayerCommand::Combat(own));
                // All of them, also those that it did nothing to, as vanilla counts.
                let count = u32::try_from(charge.met.len()).unwrap_or(u32::MAX);
                self.deed(player, || Deed::Speared { count });
            }
        }
        charge.seen = self.places_around(player);
    }

    /// What a charge that goes this fast does, `ticks` after its delay.
    fn contact(
        &self,
        player: EntityId,
        kinetic: &Kinetic,
        ticks: u64,
        (speed, relative): (f64, f64),
    ) -> Option<Contact> {
        let holds =
            |c: Option<KineticCondition>| c.is_some_and(|c| c.holds(ticks, speed, relative));
        let bonus = (relative * f64::from(kinetic.damage_multiplier)).floor();
        // The base value of the attribute, without the modifiers of the item.
        let (base, _) = self.attack_damage(player);
        #[expect(clippy::cast_possible_truncation, reason = "bounded game numbers")]
        let contact = Contact {
            damage: holds(kinetic.damage).then_some((base + bonus) as f32),
            knockback: holds(kinetic.knockback),
            dismount: holds(kinetic.dismount),
        };
        (contact.damage.is_some() || contact.knockback || contact.dismount).then_some(contact)
    }
}

/// The last tick of a use at which a charge does anything.
fn lasts(kinetic: &Kinetic) -> u64 {
    let conditions = [kinetic.dismount, kinetic.knockback, kinetic.damage];
    let most = conditions.into_iter().flatten().map(|c| c.max_ticks).max();
    u64::from(kinetic.delay) + u64::from(most.unwrap_or(0))
}
