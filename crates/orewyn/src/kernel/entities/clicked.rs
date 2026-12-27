//! A player's click with an item that the mind of a mob answers. The click waits for the
//! next tick of the mind, and its answer then changes the item
//! ([ADR-0735](../../../../../docs/adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

use orewyn_shared::world::mobs::ClickAnswer;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

/// A click that the mind of a mob has not seen yet.
#[derive(Debug, Clone)]
pub(crate) struct Clicked {
    /// Who clicked.
    pub player: EntityId,
    /// The window slot of the hand.
    pub slot: usize,
    /// The item in it.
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
        let Some((slot, item)) = used.held else {
            return false;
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

    /// Does to the item what the mind answered, if the player still holds it.
    pub(super) fn answer_click(&mut self, click: &Clicked, answer: &ClickAnswer) {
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
        if held.is_none_or(|h| h.kind.name != *item) {
            return;
        }
        match answer {
            ClickAnswer::Use if self.mode_of(player) != GameMode::Creative => {
                self.use_up(player, slot, item);
            }
            ClickAnswer::Use => {}
            ClickAnswer::Become(into) => self.fill(player, slot, into, true),
        }
    }
}
