//! A mob that turns into one of another type in place, as vanilla's `convertTo` does: by
//! lightning, by shears, or because the provider of its world's mobs says so.

use crate::kernel::entities::saving::is_mob;
use crate::kernel::entities::{Natural, living_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Turns the mob into the type that a mind names, with or without `minecraft:`. Its own
    /// type and a name that is not a mob change nothing.
    pub(super) fn become_kind(&mut self, id: EntityId, asked: &str) {
        let kind = asked.strip_prefix("minecraft:").unwrap_or(asked);
        let own = self.entities.all.get(&id).and_then(|e| e.kind.info());
        let turns = is_mob(kind) && own.is_some_and(|own| is_mob(own.name) && own.name != kind);
        // What the mind chose before may have killed it in this tick.
        let Some(e) = self.entities.all.get(&id).filter(|e| !e.wounds.is_dying()) else {
            return;
        };
        if !turns {
            return;
        }
        let (world, at) = (e.world().clone(), e.position);
        // The new mob has no chest, so its items fall out as when the mob dies.
        let chest = self.chest_spoils(id);
        if self.turn_into(id, kind).is_some() {
            for stack in chest {
                self.drop_from_entity(&world, at, stack);
            }
        }
    }

    /// Puts a mob of `kind` where the mob of `id` stands, in its seat and under its riders.
    /// It keeps the name, gear, age, tags, plugin values and leash of the old one, and can
    /// despawn only if that one could.
    pub(crate) fn turn_into(&mut self, id: EntityId, kind: &str) -> Option<EntityId> {
        let old = self.entities.all.get(&id)?;
        let (world, at, rotation) = (old.world().clone(), old.position, old.rotation);
        let (life, natural, name) = (old.life, old.natural, old.name_taken());
        let (no_ai, breaks_doors) = (old.no_ai, old.breaks_doors);
        let new = self.add_lasting(&world, kind, at, rotation[0])?;
        let old = self.entities.all.get_mut(&id)?;
        let (gear, values) = (old.gear.take(), std::mem::take(&mut old.values));
        let turned = self.entities.all.get_mut(&new)?;
        (turned.gear, turned.values) = (gear, values);
        (turned.no_ai, turned.breaks_doors) = (no_ai, breaks_doors);
        turned.natural = natural.and_then(|old| {
            let (width, height, _) = living_size(kind)?;
            let (width, height) = (width.into(), height.into());
            Some(Natural {
                width,
                height,
                ..old
            })
        });
        turned.keep_age(life);
        turned.take_name(name);
        let tags = self.entities.tags.saved(id);
        self.entities.tags.load(new, &tags);
        self.hand_over_leash(id, new);
        self.hand_over_rides(id, new);
        self.remove_entity(id);
        Some(new)
    }
}
