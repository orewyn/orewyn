//! Players take what lies within their reach.

use crate::model::GameMode;
use crate::model::item::ItemStack;

use super::{Collected, Content};
use crate::kernel::entities::Entity;
use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::item_events::PICKUP;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far from the middle of a player something is taken, sideways and up and down:
/// vanilla's player box grown by 1 and 0.5.
const SIDE: f64 = 0.3 + 1.0 + 0.125;
const BELOW: f64 = 0.5 + 0.25;
const ABOVE: f64 = 1.8 + 0.5;
/// Ticks between the orbs that a player takes.
const ORB_PAUSE: u64 = 2;

impl State {
    /// The players of a world who can pick things up, with where they stand.
    pub(super) fn collectors<'a>(
        &'a self,
        world: &'a str,
    ) -> impl Iterator<Item = (uuid::Uuid, EntityId, [f64; 3])> + 'a {
        self.players.iter().filter_map(move |(&uuid, &entity)| {
            let here = self.members.get(&entity).is_some_and(|w| w == world);
            let mode = self.worlds.with_row(entity, |c| c.mode);
            let at = self.activity.positions.get(&entity)?.block();
            let takes = mode != Some(GameMode::Spectator) && !self.deaths.is_dead(entity);
            (here && takes).then_some((uuid, entity, at))
        })
    }

    /// The players who can take `e` this tick.
    fn takers(&self, e: &Entity) -> Vec<(uuid::Uuid, EntityId)> {
        let orb = matches!(e.loose.as_ref().map(|l| &l.content), Some(Content::Orb(_)));
        let owner = e.loose.as_ref().and_then(|l| l.owner);
        let ready = |player| {
            let after = self.entities.drops.orb_after.get(&player);
            !orb || after.is_none_or(|&t| self.tick >= t)
        };
        self.collectors(e.world())
            .filter(|&(uuid, player, [x, y, z])| {
                if owner.is_some_and(|owner| owner != uuid) {
                    return false;
                }
                let [dx, dy, dz] = [e.position[0] - x, e.position[1] - y, e.position[2] - z];
                ready(player) && dx.abs() < SIDE && dz.abs() < SIDE && dy > -BELOW && dy < ABOVE
            })
            .map(|(uuid, player, _)| (uuid, player))
            .collect()
    }

    pub(super) fn pick_up(&mut self, active: &[EntityId]) {
        let watched = self.watched(PICKUP);
        for &id in active {
            let Some(e) = self.entities.all.get(&id) else {
                continue;
            };
            let Some(loose) = e.loose.as_ref().filter(|l| l.delay == 0) else {
                continue;
            };
            let content = loose.content.clone();
            let world = e.world().clone();
            let takers = self.takers(e);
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
        let taker = self.takers(e).into_iter().find(|&(_, p)| p == player);
        let (collector, _) = taker.ok_or(gone)?;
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
