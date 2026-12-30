//! Doing what nothing cancelled, if it still can be done, and putting the client right where
//! something did.

use super::{DropFrom, Intent};
use crate::kernel::events::chain::Applied;
use crate::kernel::events::wire::{ItemActKind, ItemCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn apply_item(&mut self, world: &str, call: &ItemCall) -> Applied {
        let Some((player, item, intent)) = self.inventories.asked.take(call) else {
            return Applied::Refused("it is not waiting".to_owned());
        };
        let here = self.members.get(&player).is_some_and(|w| w == world);
        if !here || self.deaths.is_dead(player) {
            return Applied::Refused("the player left the world or died".to_owned());
        }
        let done = match intent {
            Intent::Drop(from) => self.apply_drop(player, &item, call.count, from),
            Intent::Pickup(entity) => self.apply_pickup(player, entity),
            Intent::Consume(eating) => self.apply_consume(player, &eating),
            Intent::Damage { stack, slot, cost } => {
                let breaks = matches!(call.act, ItemActKind::Damage { breaks: true, .. });
                self.apply_wear(player, slot, &stack, cost, breaks)
            }
            Intent::ThrownDamage { entity, cost } => self.apply_thrown_wear(entity, cost),
        };
        match done {
            Ok(()) => Applied::Ok(Vec::new()),
            Err(why) => {
                self.show_window(player);
                Applied::Refused(why.to_owned())
            }
        }
    }

    fn apply_drop(
        &mut self,
        player: EntityId,
        item: &str,
        count: u8,
        from: DropFrom,
    ) -> Result<(), &'static str> {
        match from {
            DropFrom::Key { slot, all } => {
                let held = self
                    .inventory(player)
                    .own
                    .get(slot)
                    .and_then(Option::as_ref);
                if held.is_none_or(|s| s.kind.name != item) {
                    return Err("the item is gone");
                }
                self.drop_slot(player, slot, all);
            }
            DropFrom::Click(click) => self.click_allowed_drop(player, click, item, count),
            DropFrom::Bundle { slot } => {
                return self.drop_from_bundle(player, slot, Some((item, count)));
            }
            DropFrom::Creative(stack) => {
                self.count_drop(player, &stack);
                let cause = crate::kernel::item_flow::Cause::Creative;
                self.making(cause, |st| st.throw_item(player, stack));
            }
        }
        Ok(())
    }

    /// A cancel, or a refusal: nothing happened, and the client is shown that.
    pub(crate) fn cancel_item(&mut self, call: &ItemCall) {
        let Some((player, _, intent)) = self.inventories.asked.take(call) else {
            return;
        };
        match intent {
            // It stays on the ground, which the client never stopped seeing.
            Intent::Pickup(entity) => self.pickup_refused(player, entity),
            Intent::Consume(_) => {
                self.show_window(player);
                self.send_vitals(player);
            }
            Intent::Drop(_) | Intent::Damage { .. } | Intent::ThrownDamage { .. } => {
                self.show_window(player);
            }
        }
    }
}
