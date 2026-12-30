//! What destroys loose entities, as vanilla's `ItemEntity` and `ExperienceOrb` take damage.

use super::Loose;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::hazards;
use crate::model::item::{ItemData, Resists};

/// The health of a new item or orb.
pub(crate) const HEALTH: i32 = 5;
/// What lava takes each tick.
const LAVA: f32 = 4.0;

/// A source of damage to loose entities.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Danger {
    Fire,
    Explosion,
    Cactus,
}

impl Loose {
    /// Takes `amount` of damage, unless the item resists it. Returns whether nothing is left.
    pub(crate) fn hurt(&mut self, data: &ItemData, danger: Danger, amount: f32) -> bool {
        let resists = self.item().map_or_else(Resists::default, |stack| {
            let format = data
                .format
                .as_ref()
                .filter(|_| !stack.components.is_empty());
            let own = format.and_then(|f| f.resists(&stack.components));
            own.unwrap_or(stack.kind.resists)
        });
        let immune = match danger {
            Danger::Fire => resists.fire,
            Danger::Explosion => resists.explosion,
            Danger::Cactus => resists.cactus,
        };
        if !immune {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_precision_loss,
                reason = "vanilla cuts the health to a whole number"
            )]
            let left = (self.health as f32 - amount) as i32;
            self.health = left;
        }
        self.health <= 0
    }
}

/// What the blocks around a loose entity do to it in one tick.
// ponytail: an item that leaves a fire does not stay alight. Upgrade path: fire ticks, as
// mobs have.
fn touched(chunks: &WorldChunks, at: [f64; 3], size: f64) -> [(Danger, f32); 2] {
    let found = hazards(chunks, at, size, size);
    [
        (Danger::Fire, if found.lava { LAVA } else { found.fire }),
        (Danger::Cactus, if found.cactus { 1.0 } else { 0.0 }),
    ]
}

impl State {
    /// Lets fire, lava and cactus hurt a loose entity. Returns whether they destroyed it.
    pub(super) fn scorch(&mut self, id: EntityId) -> bool {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return false;
        };
        let Some(chunks) = self.chunks.get(e.world()) else {
            return false;
        };
        let at = e.position;
        let Some(loose) = &mut e.loose else {
            return false;
        };
        let data = &self.inventories.data;
        touched(chunks, at, super::size_of(loose))
            .into_iter()
            .any(|(danger, amount)| amount > 0.0 && loose.hurt(data, danger, amount))
    }

    /// Removes a loose entity that was destroyed, and spills what its item held.
    pub(crate) fn destroy_loose(&mut self, id: EntityId) {
        self.entity_destroyed(id);
        self.spill_contents(id);
        self.remove_entity(id);
    }

    /// Lays out what a bundle or a shulker box held where it lies. Other items keep what
    /// they hold to themselves, as a loaded crossbow does in vanilla.
    fn spill_contents(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let Some(stack) = e.loose.as_ref().and_then(|l| l.item()) else {
            return;
        };
        let name = &stack.kind.name;
        if !(name.ends_with("shulker_box") || name.ends_with("bundle")) {
            return;
        }
        let data = &self.inventories.data;
        let held = data.format.as_ref();
        let held = held.and_then(|f| f.contents(&data.table, &stack.components));
        let Some((_, inside)) = held else {
            return;
        };
        let (world, at) = (e.world().to_owned(), e.position);
        for stack in inside {
            self.fling_item(&world, at, [0.0, 0.2, 0.0], stack);
        }
    }
}
