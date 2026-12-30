//! The mob of a spawn egg, which appears as one of the spawn cycle does.

use orewyn_shared::world::spawning::NewMob;

use crate::kernel::combat::Difficulty;
use crate::kernel::entities::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemEntity;

impl State {
    /// The mob of a spawn egg. One that the spawn cycle knows despawns like any other; the
    /// rest, such as a villager or a golem, stay. Returns whether it appeared.
    pub(crate) fn spawn_from_egg(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> bool {
        self.egg_mob(world, kind, position, yaw).is_some()
    }

    /// The mob of a spawn egg that says more than its type.
    pub(crate) fn spawn_from_item(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
        data: Option<&ItemEntity>,
    ) -> bool {
        // The data of an egg can name any type, such as a player.
        if living_size(kind).is_none() {
            return false;
        }
        let Some(id) = self.egg_mob(world, kind, position, yaw) else {
            return false;
        };
        if let Some(data) = data {
            self.dress_from_egg(id, kind, data);
        }
        true
    }

    /// Gives a new mob what its egg says of it beyond the type.
    pub(crate) fn dress_from_egg(&mut self, id: EntityId, kind: &str, data: &ItemEntity) {
        self.wear(id, kind, data.nbt.clone());
        // A named mob never despawns.
        if data.named
            && let Some(entity) = self.entities.all.get_mut(&id)
        {
            entity.natural = None;
        }
    }

    /// Gives a new mob the looks, name and gear of `nbt`, entity NBT that is also kept for when it
    /// is saved.
    ///
    /// `ponytail:` of the rest, only `NoAI` is run; what the NBT says of anything else, such as
    /// health, is kept and not run. Upgrade path: with what the kernel runs of saved mobs.
    pub(crate) fn wear(&mut self, id: EntityId, kind: &str, nbt: Vec<u8>) {
        // A command or a spawn egg made what it wears.
        let gear = self.gear_of(kind, &nbt);
        for stack in gear.iter().flat_map(|g| g.items.iter().flatten()) {
            self.command_made(stack);
        }
        self.wear_made(id, kind, nbt);
    }

    /// [`wear`](Self::wear) for what nothing made now, such as the mob of a bucket.
    pub(super) fn wear_made(&mut self, id: EntityId, kind: &str, nbt: Vec<u8>) {
        let format = self.player_settings.items.format.as_ref();
        let mut looks = format.map(|f| f.appearance(kind, &nbt)).unwrap_or_default();
        looks.extend(self.carried_of(kind, &nbt));
        let gear = self.gear_of(kind, &nbt);
        let nbt = self.entities.tags.take_from(id, nbt);
        let Some(entity) = self.entities.all.get_mut(&id) else {
            return;
        };
        entity.describe(looks);
        // What the NBT says nothing of, the new mob keeps.
        if gear.is_some() {
            entity.gear = gear;
        }
        entity.keep(nbt);
    }

    pub(crate) fn egg_mob(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> Option<EntityId> {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let chunks = self.chunks.get(world)?;
        EntityKind::by_name(kind)?;
        let seed = chunks.seed().cast_unsigned();
        let spawning = chunks.providers.spawning.as_ref();
        if peaceful && spawning.is_some_and(|s| s.monster(kind)) {
            return None;
        }
        let size = spawning.and_then(|s| s.size(kind));
        let [width, height] = size.unwrap_or_default();
        let mob = NewMob {
            kind: kind.to_owned(),
            position: position.into(),
            yaw,
            width,
            height,
            rule: None,
            looks: None,
        };
        let id = self.add_natural(world, seed, &mob, None);
        if let Some(id) = id {
            self.outfit(id);
        }
        if size.is_none()
            && let Some(entity) = id.and_then(|id| self.entities.all.get_mut(&id))
        {
            entity.natural = None;
        }
        id
    }
}
