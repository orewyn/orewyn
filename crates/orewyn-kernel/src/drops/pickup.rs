//! Players take what lies within their reach.

use crate::model::item::ItemStack;

use super::{Collected, Content};
use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::item_events::PICKUP;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Ticks between the orbs that a player takes.
const ORB_PAUSE: u64 = 2;

impl State {
    pub(super) fn pick_up(&mut self, active: &[EntityId]) {
        let watched = self.watched(PICKUP);
        let mut found = self.within_reach();
        for &id in active {
            let Some(mut takers) = found.remove(&id) else {
                continue;
            };
            let Some(e) = self.entities.all.get(&id) else {
                continue;
            };
            let Some(loose) = &e.loose else {
                continue;
            };
            let content = loose.content.clone();
            let world = e.world().clone();
            if matches!(content, Content::Orb(_)) {
                let after = &self.entities.drops.orb_after;
                takers.retain(|(_, p)| after.get(p).is_none_or(|&t| self.tick >= t));
            }
            if let Content::Item(stack) = &content
                && watched
            {
                // Who was just refused leaves it to the next one.
                let taker = takers
                    .into_iter()
                    .find(|&(_, p)| !self.refused_pickup(p, id) && self.fits(p, stack));
                if let Some((_, player)) = taker {
                    self.hold_pickup(player, id, &stack.kind.name, stack.count);
                }
                continue;
            }
            // The next one in reach takes what the first has no room for.
            for (collector, player) in takers {
                let (amount, gone) = match &content {
                    Content::Item(stack) => self.take_item(id, player, stack.clone()),
                    Content::Orb(value) => {
                        self.entities
                            .drops
                            .orb_after
                            .insert(player, self.tick + ORB_PAUSE);
                        let left = self.mend(player, *value);
                        let cause = ExperienceCause::Orb;
                        self.change_experience(player, left.into(), false, cause);
                        (1, true)
                    }
                };
                if self.collected(&world, id, collector, amount, gone) {
                    break;
                }
            }
        }
    }

    /// Shows that a player took `amount` of an entity. Returns whether anything was taken.
    fn collected(
        &mut self,
        world: &str,
        id: EntityId,
        collector: uuid::Uuid,
        amount: u32,
        gone: bool,
    ) -> bool {
        if amount == 0 {
            return false;
        }
        self.entities.drops.collected.push(Collected {
            world: world.to_owned(),
            entity: id,
            collector,
            amount,
        });
        if gone {
            self.remove_entity(id);
        }
        true
    }

    /// Takes an item whose pickup the plugins allowed, if it is still in reach.
    pub(crate) fn apply_pickup(
        &mut self,
        player: EntityId,
        id: EntityId,
    ) -> Result<(), &'static str> {
        let gone = "the item is out of reach";
        let e = self.entities.all.get(&id).ok_or(gone)?;
        if e.shot.is_some() {
            return self.apply_arrow_pickup(player, id);
        }
        let loose = e.loose.as_ref().filter(|l| l.delay == 0).ok_or(gone)?;
        let Content::Item(stack) = &loose.content else {
            return Err(gone);
        };
        let (stack, world) = (stack.clone(), e.world().clone());
        let taker = self
            .collectors()
            .into_iter()
            .find(|c| c.entity == player && c.reaches(e));
        let collector = taker.ok_or(gone)?.uuid;
        let (amount, all) = self.take_item(id, player, stack);
        if !self.collected(&world, id, collector, amount, all) {
            return Err("the inventory has no room");
        }
        Ok(())
    }

    pub(crate) fn fits(&self, player: EntityId, stack: &ItemStack) -> bool {
        self.inventories
            .players
            .get(&player)
            .is_none_or(|i| i.fits(stack))
    }

    /// Puts an item entity's stack into the inventory; what does not fit stays on the ground.
    /// Returns how many went, and whether that was all.
    fn take_item(&mut self, id: EntityId, player: EntityId, stack: ItemStack) -> (u32, bool) {
        let had = stack.count;
        let name = stack.kind.name.clone();
        let left = self.store(player, stack).map_or(0, |s| s.count);
        if left < had {
            // As vanilla: the whole stack, also when only a part of it fits.
            self.picked_up(player, &name, u32::from(had));
            self.show_window(player);
            if left > 0 {
                self.set_count(id, left);
            }
        }
        (u32::from(had - left), left == 0)
    }
}
