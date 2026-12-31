//! Letting a mob out of its bucket again, as in vanilla. A plugin takes it into one.

use orewyn_shared::world::mobs::Life;
use orewyn_shared::world::ticks::Released;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;

/// What a client fills by itself when it clicks some mobs, such as a cod or a cow.
const FILLED_BY_THE_CLIENT: [&str; 2] = ["minecraft:bucket", "minecraft:water_bucket"];

impl State {
    /// Shows the player what they hold again after a click with a bucket that no plugin
    /// answered. Returns `false`, so that the click goes on.
    pub(super) fn resync_bucket(
        &mut self,
        player: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let held = self.used_item(player, hand, queued);
        if held.is_some_and(|(_, item)| FILLED_BY_THE_CLIENT.contains(&item.as_str())) {
            self.show_window(player);
        }
        false
    }

    /// The mob of a bucket appears with the name and looks that the bucket kept. It never
    /// despawns.
    pub(crate) fn release_from_bucket(&mut self, world: &str, released: &Released) {
        let Released {
            kind,
            at,
            components,
        } = released;
        let Some(id) = self.egg_mob(world, kind, (*at).into(), 0.0) else {
            return;
        };
        let format = self.inventories.data.format.clone();
        let Some(entity) = self.entities.all.get_mut(&id) else {
            return;
        };
        entity.natural = None;
        let Some(format) = format else {
            return;
        };
        let (nbt, age) = format.unbucketed(kind, components);
        // A tadpole's age stays in its NBT: the life of an animal would count it down.
        if matches!(*kind, "axolotl" | "sulfur_cube") {
            let life = Life { age, love: 0 };
            if life.is_baby() {
                entity.grown_to(life);
            }
            entity.life = life;
        }
        if !nbt.is_empty() {
            // What the mob holds was in the bucket: no command made it.
            self.wear_made(id, kind, nbt);
        }
    }
}
