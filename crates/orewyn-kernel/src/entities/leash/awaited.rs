//! A leash to a mob is saved as the UUID of the mob, which may load after what it leads.

use orewyn_shared::world::SavedLeash;
use orewyn_shared::world::game_rules::ENTITY_DROPS;
use uuid::Uuid;

use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The ticks that vanilla waits for a saved holder before the lead drops.
const PATIENCE: u32 = 100;

/// A saved holder that is not there yet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Awaited {
    holder: Uuid,
    ticks: u32,
}

impl State {
    /// Waits for the mob with `uuid` to hold `id` again.
    pub(crate) fn await_holder(&mut self, id: EntityId, uuid: [u8; 16]) {
        let holder = Uuid::from_bytes(uuid);
        let ticks = 0;
        self.entities
            .awaited
            .entry(id)
            .or_insert(Awaited { holder, ticks });
    }

    /// The form in which a leash to `holder` is saved. A player's is not saved, and a boat
    /// has no UUID that lasts.
    ///
    /// `ponytail:` so a leash that a boat holds is gone after its chunk unloads. Upgrade path:
    /// a saved UUID for boats.
    pub(crate) fn saved_holder(&self, holder: EntityId) -> Option<SavedLeash> {
        let e = self.entities.all.get(&holder)?;
        Some(if self.entities.knots.contains(&holder) {
            SavedLeash::Fence(block_of(e.position).into())
        } else {
            SavedLeash::Entity(e.uuid.into_bytes())
        })
    }

    /// The saved form of the leash of the mob `id`.
    pub(crate) fn saved_leash(&self, id: EntityId, held: Option<EntityId>) -> Option<SavedLeash> {
        let awaited = || {
            let waits = self.entities.awaited.get(&id)?;
            Some(SavedLeash::Entity(waits.holder.into_bytes()))
        };
        held.and_then(|h| self.saved_holder(h)).or_else(awaited)
    }

    pub(super) fn find_awaited(&mut self) {
        let waiting: Vec<(EntityId, Awaited)> = self
            .entities
            .awaited
            .iter()
            .map(|(&i, &a)| (i, a))
            .collect();
        for (id, mut waits) in waiting {
            let Some(world) = self.tether(id).map(|t| t.world.into_owned()) else {
                self.entities.awaited.remove(&id);
                continue;
            };
            // Vanilla saves a player who holds a leash the same way.
            let player = self.players.get(&waits.holder).copied();
            let found = player.or_else(|| Some(self.entities.find(waits.holder)?.0));
            if let Some(holder) = found.filter(|&h| self.holder(h, &world).is_some()) {
                self.set_leash(id, Some(holder));
                continue;
            }
            waits.ticks += 1;
            if waits.ticks <= PATIENCE {
                self.entities.awaited.insert(id, waits);
                continue;
            }
            // Which takes the saved leash off a boat too.
            self.set_leash(id, None);
            if self.rules_of(&world).bool(ENTITY_DROPS) {
                self.drop_lead(id);
            }
        }
    }
}
