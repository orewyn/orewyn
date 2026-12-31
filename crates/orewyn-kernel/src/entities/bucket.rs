//! Scooping a mob up with a bucket and letting it out again, as in vanilla: a water bucket
//! takes a fish, an axolotl or a tadpole.

use orewyn_shared::world::mobs::Life;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::Released;

use super::sizes::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Bucketed, GameMode, Hand, NamedSound, SoundCategory};

const WATER_BUCKET: &str = "minecraft:water_bucket";
const EMPTY_BUCKET: &str = "minecraft:bucket";

/// The bucket that takes up a mob of the type, the item that it becomes and the sound of it.
fn bucket_of(kind: &str) -> Option<(&'static str, String, &'static str)> {
    let (vessel, sound) = match kind {
        "cod" | "salmon" | "pufferfish" | "tropical_fish" => {
            (WATER_BUCKET, "item.bucket.fill_fish")
        }
        "axolotl" => (WATER_BUCKET, "item.bucket.fill_axolotl"),
        "tadpole" => (WATER_BUCKET, "item.bucket.fill_tadpole"),
        _ => return None,
    };
    Some((vessel, format!("minecraft:{kind}_bucket"), sound))
}

impl State {
    /// Returns whether `target` went into the bucket in the hand.
    pub(super) fn scoop(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let mode = self.mode_of(player);
        if mode == GameMode::Spectator {
            return false;
        }
        let Some((slot, held)) = self.used_item(player, hand, queued) else {
            return false;
        };
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        if self.members.get(&player) != Some(e.world()) {
            return false;
        }
        // `ponytail:` the client of one who tries a plugin's fish no longer sees it until
        // it is tracked again. Upgrade path: send its spawn again.
        if e.owner.is_some() {
            self.show_window(player);
            return false;
        }
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return false;
        };
        let (Some((vessel, item, sound)), Some((width, height, _))) =
            (bucket_of(kind), living_size(kind))
        else {
            // The client fills an empty bucket by itself on some mobs, such as a cow.
            if held == EMPTY_BUCKET {
                self.show_window(player);
            }
            return false;
        };
        if held != vessel {
            return false;
        }
        let (world, position) = (e.world().clone(), e.position);
        if !self.use_reaches(
            player,
            Aabb::of_entity(position.into(), width.into(), height.into()),
        ) {
            // The client has filled its bucket already.
            self.show_window(player);
            return false;
        }
        let Some(filled) = self.filled(target, kind, &item) else {
            return false;
        };
        let sound = NamedSound {
            name: format!("minecraft:{sound}"),
            category: SoundCategory::Neutral,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(&world, position, &sound);
        self.remove_entity(target);
        // In creative mode the bucket stays in the hand and the mob's one is added.
        self.give_filled(player, slot, filled, false);
        self.bucket_deed(player, item);
        true
    }

    /// The item of a bucket with the entity `target` in it.
    fn filled(&self, target: EntityId, kind: &str, item: &str) -> Option<ItemStack> {
        let data = &self.inventories.data;
        let mut filled = ItemStack::new(data.table.get(item)?, 1)?;
        let e = self.entities.all.get(&target)?;
        // What it holds or wears is in its gear, not yet in its NBT.
        let mut nbt = e.kept.as_deref().map_or_else(Vec::new, |k| k.nbt.clone());
        self.write_gear(e, &mut nbt);
        let mob = Bucketed {
            nbt: &nbt,
            metadata: &e.metadata,
            age: e.life.age,
        };
        filled.components = data.format.as_ref()?.bucketed(kind, &mob).into();
        Some(filled)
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
