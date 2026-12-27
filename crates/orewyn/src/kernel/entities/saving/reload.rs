//! A live entity takes up a changed copy of what is saved of it, as vanilla loads it again.

use orewyn_shared::world::SavedEntity;

use super::revive::restore;
use crate::kernel::entities::Natural;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Puts `new` onto the entity `id`, of which `old` was saved. Its type, UUID and riders
    /// stay.
    pub(crate) fn load_entity(&mut self, id: EntityId, old: &SavedEntity, new: &SavedEntity) {
        let format = self.worlds.item_data().ok().and_then(|d| d.format.clone());
        // What its old data made it show goes, so that a removed key shows no more.
        let shown: Vec<u8> = format.iter().flat_map(|f| f.appearance(&old.kind, &old.nbt))
            .map(|(index, _)| index)
            .collect();
        let loose = new.loose.as_ref().and_then(|l| self.revive_loose(l));
        let gear = self.gear_of(&new.kind, &new.nbt);
        let Some(mut entity) = self.entities.all.remove(&id) else {
            return;
        };
        let riders = entity.kept.take().map(|k| k.passengers).unwrap_or_default();
        entity.wounds.effects = Default::default();
        let loose = loose.or_else(|| entity.loose.take());
        entity.position = new.position;
        restore(&mut entity, new, loose);
        entity.metadata.retain(|(index, _)| !shown.contains(index));
        self.show_stored(&mut entity, new);
        if new.life != old.life {
            entity.grown_to(new.life);
        }
        if new.persistent {
            entity.natural = None::<Natural>;
        }
        if let Some(kept) = entity.kept.as_mut() {
            kept.passengers = riders;
        }
        entity.fit_body();
        entity.gear = gear;
        self.entities.all.insert(id, entity);
        self.entities.tags.replace(id, &new.tags);
        // Clients see the health and the effects that it has now.
        if let Some(target) = self.mob_at(id) {
            self.keep_mob(id, &target.living);
        }
    }
}
