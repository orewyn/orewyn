//! A live entity takes up a changed copy of what is saved of it, as vanilla loads it again.

use crate::kernel::blocks::sweeps::{Mover, forget};
use orewyn_shared::world::SavedEntity;

use super::restore::restore;
use crate::kernel::combat::Effects;
use crate::kernel::entities::Natural;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::GEAR_SLOTS;

impl State {
    /// Puts `new` onto the entity `id`, of which `old` was saved. Its type, UUID and riders
    /// stay.
    pub(crate) fn load_entity(&mut self, id: EntityId, old: &SavedEntity, new: &SavedEntity) {
        let format = self.worlds.item_data().ok().and_then(|d| d.format.clone());
        // Only what the change changed: the old data may lag behind what the entity shows.
        let looks = |e: &SavedEntity| {
            let looks = format.as_ref().map(|f| f.appearance(&e.kind, &e.nbt));
            looks.unwrap_or_default()
        };
        let (mut before, mut after) = (looks(old), looks(new));
        before.extend(self.carried_of(&old.kind, &old.nbt));
        after.extend(self.carried_of(&new.kind, &new.nbt));
        let loose = new.loose.as_ref().and_then(|l| self.revive_loose(l));
        let gear = self.gear_of(&new.kind, &new.nbt);
        let Some(mut entity) = self.entities.all.remove(&id) else {
            return;
        };
        let riders = entity.kept.take().map(|k| k.passengers).unwrap_or_default();
        entity.wounds.effects = Effects::default();
        let loose = loose.or_else(|| entity.loose.take());
        entity.position = new.position.into();
        forget(self.chunks.values_mut(), Mover::Entity(id));
        restore(&mut entity, new, loose);
        // A value that is gone goes back to its default, which players must be told.
        let gone = before.iter().filter(|b| !after.iter().any(|a| a.0 == b.0));
        for (index, value) in gone {
            match value.unset(&new.kind, *index) {
                Some(unset) => entity.describe(vec![(*index, unset)]),
                None => entity.metadata.retain(|(i, _)| i != index),
            }
        }
        entity.describe(after.into_iter().filter(|a| !before.contains(a)).collect());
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
        let worn = entity.gear.clone().unwrap_or_default();
        entity.gear = gear;
        let wears = entity.gear.clone().unwrap_or_default();
        self.entities.all.insert(id, entity);
        for ((slot, was), is) in GEAR_SLOTS.into_iter().zip(worn.items).zip(wears.items) {
            if was != is {
                self.show_gear(id, slot, is);
            }
        }
        self.entities.tags.replace(id, &new.tags);
        // Clients see the health and the effects that it has now.
        if new.health.is_some_and(|h| h <= 0.0) {
            self.kill_entity(id);
        } else if let Some(target) = self.mob_at(id) {
            self.keep_mob(id, &target.living);
        }
    }
}
