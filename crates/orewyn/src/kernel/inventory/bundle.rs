//! What a player does with a bundle beside clicks: scrolling in it, using it to empty it, and
//! what comes out of one that is destroyed.

use crate::kernel::item_events::{DROP, DropFrom};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{Bundle, ItemStack};
use crate::model::{GameMode, Hand};

use super::layout;

/// Vanilla's use of a bundle: one stack at once, then after ten ticks one every second tick.
const USE_TICKS: u32 = 200;
const FIRST_REPEAT: u32 = 10;

/// A bundle that is being emptied.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Emptying {
    hand: Hand,
    /// The window slot of the bundle.
    slot: usize,
    /// Ticks that it has been used.
    age: u32,
}

impl State {
    fn bundle(&self, stack: &ItemStack) -> Option<Bundle> {
        let data = &self.inventories.data;
        Bundle::open(data.format.as_deref()?, &data.table, stack)
    }

    /// Scrolls in the bundle in a slot of the open screen: to the stack `index`, or to none
    /// for the one that is picked already and for what the bundle does not have.
    pub(crate) fn select_in_bundle(&mut self, player: EntityId, slot: i32, index: i32) {
        let open = self.inventory(player).open.clone();
        if open.as_ref().is_some_and(|o| !self.still_valid(player, o)) {
            return;
        }
        let layout = layout::of(open.as_ref());
        let slots = self.assemble(player, open.as_ref(), &layout);
        let there = usize::try_from(slot).ok().and_then(|i| slots.get(i));
        let Some(stack) = there.and_then(|s| s.stack.clone()) else {
            return;
        };
        let Some(bundle) = self.bundle(&stack) else {
            return;
        };
        let inventory = self.inventory(player);
        let before = inventory.picked.take().filter(|(s, _)| *s == stack);
        inventory.picked = usize::try_from(index)
            .ok()
            .filter(|&i| i < bundle.stacks.len() && before.is_none_or(|(_, was)| was != i))
            .map(|i| (stack, i));
    }

    /// Starts to empty the bundle in a hand. Returns whether the hand holds one.
    pub(crate) fn start_emptying(&mut self, player: EntityId, hand: Hand) -> bool {
        let Some((slot, _)) = self.in_hand(player, hand) else {
            return false;
        };
        let held = self.inventory(player).own.get(slot).cloned().flatten();
        if held.is_none_or(|s| self.bundle(&s).is_none()) {
            return false;
        }
        if self.game_mode(player) != GameMode::Spectator {
            self.empty_once(player, slot);
            // Who let go already gets the one stack and no more.
            let age = 0;
            let emptying = (!self.food_let_go(player)).then_some(Emptying { hand, slot, age });
            self.inventory(player).emptying = emptying;
        }
        true
    }

    /// Whether a player empties the bundle that it still holds.
    pub(crate) fn empties(&self, player: EntityId) -> bool {
        let inventory = self.inventories.players.get(&player);
        inventory.is_some_and(|i| i.emptying.is_some())
    }

    /// One tick of the use of a bundle.
    pub(crate) fn tick_emptying(&mut self, player: EntityId) {
        let Some(mut emptying) = self.inventory(player).emptying else {
            return;
        };
        emptying.age += 1;
        let held = self.in_hand(player, emptying.hand);
        let held = held.is_some_and(|(slot, _)| slot == emptying.slot);
        let goes_on = held && emptying.age < USE_TICKS;
        self.inventory(player).emptying = goes_on.then_some(emptying);
        if goes_on && emptying.age > FIRST_REPEAT && emptying.age % 2 == 0 {
            self.empty_once(player, emptying.slot);
        }
    }

    /// Throws one stack out of the bundle in `slot`, once the plugins allow the drop.
    fn empty_once(&mut self, player: EntityId, slot: usize) {
        if !self.watched(DROP) {
            // A slot with no bundle or an empty one gives nothing.
            let _ = self.drop_from_bundle(player, slot, None);
            return;
        }
        let held = self.inventory(player).own.get(slot).cloned().flatten();
        let next = held.and_then(|s| {
            let picked = self.picked_in(player, &s);
            self.bundle(&s)?.take(picked)
        });
        if let Some(next) = next {
            self.hold_drop(
                player,
                &next.kind.name,
                next.count,
                DropFrom::Bundle { slot },
            );
        }
    }

    fn picked_in(&mut self, player: EntityId, bundle: &ItemStack) -> Option<usize> {
        let (stack, at) = self.inventory(player).picked.as_ref()?;
        (stack == bundle).then_some(*at)
    }

    /// Takes the next stack out of the bundle in `slot` and throws it. With `asked`, only if
    /// it is still that item and count.
    pub(crate) fn drop_from_bundle(
        &mut self,
        player: EntityId,
        slot: usize,
        asked: Option<(&str, u8)>,
    ) -> Result<(), &'static str> {
        const GONE: &str = "the item is gone";
        let held = self.inventory(player).own.get(slot).cloned().flatten();
        let held = held.ok_or(GONE)?;
        let mut bundle = self.bundle(&held).ok_or(GONE)?;
        let out = bundle.take(self.picked_in(player, &held)).ok_or(GONE)?;
        if asked.is_some_and(|(item, count)| out.kind.name != item || out.count != count) {
            return Err(GONE);
        }
        let left = bundle.close(&held).ok_or(GONE)?;
        let inventory = self.inventory(player);
        inventory.picked = None;
        if let Some(there) = inventory.own.get_mut(slot) {
            *there = Some(left);
        }
        self.count_drop(player, &out);
        self.throw_item(player, out);
        self.show_window(player);
        Ok(())
    }

    /// Lays out what a bundle held that is about to be destroyed where it lies.
    pub(crate) fn spill_bundle(&mut self, entity: EntityId) {
        let Some(e) = self.entities.all.get(&entity) else {
            return;
        };
        let held = e.loose.as_ref().and_then(|l| l.item());
        let Some(bundle) = held.and_then(|s| self.bundle(s)) else {
            return;
        };
        let (world, at) = (e.world().to_owned(), e.position);
        for stack in bundle.stacks {
            self.fling_item(&world, at, [0.0, 0.2, 0.0], stack);
        }
    }
}
