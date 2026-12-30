//! What happens to a hold in each tick: the look, the step and the wear.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::packed;
use orewyn_shared::world::rays::{BlockHit, Blocks, Fluids, Shape};

use super::{BlockHold, HeldNote};
use crate::kernel::boat::float::Sea;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{EquipmentSlot, GameMode};

/// The most durability that one step costs.
const MOST_WEAR: u32 = 1000;

impl State {
    /// Gives the plugin the steps or the ends of one world, and takes the wear of the steps.
    pub(in crate::claims) fn call_holds(&mut self, world: &str, notes: &[HeldNote]) {
        let Some(HeldNote { plugin, ended, .. }) = notes.first() else {
            return;
        };
        let Some(owner) = self.claims.number(plugin) else {
            return;
        };
        let uses = notes.iter().map(|n| n.call.clone()).collect();
        let ask = if *ended {
            Ask::HeldEnds(uses)
        } else {
            Ask::Held(uses)
        };
        if let Some(Done::Wear(wear)) = self.lend(world, owner, ask) {
            self.wear_holds(notes, &wear);
        }
    }

    /// One tick of every hold: the plugin hears where the player looks, or that it ended.
    pub(crate) fn tick_block_holds(&mut self) {
        self.forget_releases();
        let users: Vec<(EntityId, BlockHold)> = self
            .players
            .values()
            .filter_map(|&p| Some((p, self.melee.fighters.get(&p)?.block.held.clone()?)))
            .collect();
        for (player, mut hold) in users {
            let ticks = u32::try_from(self.tick - hold.since).unwrap_or(u32::MAX);
            // The first step is the tick after the start.
            if ticks == 0 {
                continue;
            }
            match self.held_look(player, &hold).filter(|_| ticks < hold.most) {
                Some(hit) => {
                    hold.call.at = packed::block(hit.pos);
                    hold.call.face = hit.face as u8;
                    hold.call.ticks = ticks;
                    self.note_hold(player, &hold, false);
                    self.fighter(player).block.held = Some(hold);
                }
                None => {
                    self.end_block_hold(player);
                }
            }
        }
    }

    /// A release counts only for the click that still waits, not for one that was refused.
    fn forget_releases(&mut self) {
        for &player in self.players.values() {
            if let Some(fighter) = self.melee.fighters.get_mut(&player)
                && !self.actions.awaits_block_use(player)
            {
                fighter.block.released = false;
            }
        }
    }

    /// The block that the player looks at, if the hold goes on there.
    fn held_look(&mut self, player: EntityId, hold: &BlockHold) -> Option<BlockHit> {
        if self.deaths.is_dead(player)
            || self.game_mode(player) == GameMode::Spectator
            || self.members.get(&player) != Some(&hold.world)
            || !self.keeps_item(player, hold)
        {
            return None;
        }
        let look = self.activity.positions.get(&player);
        let look = look.map(|p| [p.yaw, p.pitch])?;
        let (eyes, end) = self.sight(player, look)?;
        let chunks = self.chunks.get(&hold.world)?;
        let physics = chunks.providers.physics.clone()?;
        let what = Blocks {
            shape: Shape::Outline,
            fluids: Fluids::None,
            through: Vec::new(),
        };
        let sea = Sea {
            chunks,
            physics: &*physics,
        };
        let hit = physics.trace(&sea, eyes.into(), end.into(), &what)?;
        let claimed = &chunks.ticks.claimed;
        let owner = claimed.owner(hit.state, BlockHook::HeldUse)?;
        (self.claims.id(owner) == Some(&hold.plugin)).then_some(hit)
    }

    /// Takes from the item of each step the durability that the plugin answered.
    fn wear_holds(&mut self, steps: &[HeldNote], wear: &[u32]) {
        for (step, &cost) in steps.iter().zip(wear) {
            let slot = if step.call.off_hand {
                EquipmentSlot::OffHand
            } else {
                EquipmentSlot::MainHand
            };
            let held = self.item_in(step.player, slot).unwrap_or_default();
            if cost > 0 && held == step.call.item {
                self.wear_worn(step.player, slot, cost.min(MOST_WEAR));
            }
        }
    }
}
