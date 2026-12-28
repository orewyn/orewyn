//! A player's click with an item or an empty hand that the mind of a mob answers. The click
//! waits for the next tick of the mind, and its answer then changes the item
//! ([ADR-0735](../../../../docs/adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

use orewyn_shared::world::mobs::{ClickAnswer, EMPTY_HAND};

use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{EquipmentSlot, GameMode, Hand};

/// A click that the mind of a mob has not seen yet.
#[derive(Debug, Clone)]
pub(crate) struct Clicked {
    /// Who clicked.
    pub player: EntityId,
    /// The window slot of the hand.
    pub slot: usize,
    /// The item in it, or [`EMPTY_HAND`].
    pub item: String,
}

impl State {
    /// Returns whether the click goes to the mind of the mob, which then nothing else handles.
    pub(super) fn click_mind(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let (slot, item) = match used.held {
            Some(held) => held,
            // An empty off hand is no click of its own.
            None if hand == Hand::Main => {
                (self.hand_slot(player, hand, queued), EMPTY_HAND.to_owned())
            }
            None => return false,
        };
        let mobs = self
            .chunks
            .get(&used.world)
            .and_then(|c| c.providers.mobs.as_ref());
        let answers = mobs.is_some_and(|m| m.answers_click(used.kind, &item));
        // A rider does not think.
        let thinks = self
            .entities
            .all
            .get(&target)
            .is_some_and(|e| e.vehicle.is_none());
        if !answers || !thinks {
            return false;
        }
        // Two clicks in one tick are one.
        let click = Clicked { player, slot, item };
        self.entities.clicks.entry(target).or_insert(click);
        // The client may have changed the item already.
        self.show_window(player);
        true
    }

    /// Does to the item what the mind of `mob` answered, if the player still holds it, or
    /// still nothing.
    pub(super) fn answer_click(&mut self, mob: EntityId, click: &Clicked, answer: &ClickAnswer) {
        let Clicked { player, slot, item } = click;
        let (player, slot) = (*player, *slot);
        if !self.members.contains_key(&player) || self.deaths.is_dead(player) {
            return;
        }
        let held = self
            .inventory(player)
            .own
            .get(slot)
            .and_then(Option::as_ref);
        if held.map_or(EMPTY_HAND, |h| h.kind.name.as_str()) != item {
            return;
        }
        match answer {
            ClickAnswer::Use if self.mode_of(player) != GameMode::Creative => {
                self.use_up(player, slot, item);
            }
            ClickAnswer::Use => {}
            ClickAnswer::Become(into) => self.fill(player, slot, into, true),
            ClickAnswer::Give => self.give_mob(mob, player, slot),
            ClickAnswer::Take => self.take_from_mob(mob, player, slot),
        }
    }

    /// Moves one of the item in `slot` into the empty main hand of the mob. Creative mode
    /// keeps the item, so the mob gets a new one.
    fn give_mob(&mut self, mob: EntityId, player: EntityId, slot: usize) {
        let held = self
            .inventory(player)
            .own
            .get(slot)
            .and_then(Option::as_ref);
        let Some(one) = held.and_then(|stack| stack.with_count(1)) else {
            return;
        };
        if self.holds_something(mob) {
            return;
        }
        if self.mode_of(player) == GameMode::Creative {
            self.made_flow(&one, Cause::Creative);
        } else {
            let _ = self.inventory(player).take_one(slot);
        }
        self.keep_in_hand(mob, one);
        self.show_window(player);
    }

    /// Gives the player what the mob holds: into `slot` if it is empty, else wherever there
    /// is room.
    fn take_from_mob(&mut self, mob: EntityId, player: EntityId, slot: usize) {
        let held = self.entities.all.get(&mob).and_then(|e| e.gear.as_ref());
        let Some(stack) = held.and_then(|g| g.get(EquipmentSlot::MainHand)).cloned() else {
            return;
        };
        self.empty_hand(mob);
        match self.inventory(player).own.get_mut(slot) {
            Some(free) if free.is_none() => *free = Some(stack),
            _ => self.store_or_drop(player, stack),
        }
        self.show_window(player);
    }
}
