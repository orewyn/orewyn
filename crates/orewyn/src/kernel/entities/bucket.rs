//! Scooping a mob up with a water bucket and letting it out again (vanilla's `Bucketable`
//! and `MobBucketItem`).

use orewyn_shared::world::mobs::Life;
use orewyn_shared::world::ticks::Released;

use super::{Kept, sizes::living_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Bucketed, GameMode, Hand, NamedSound, SoundCategory};

const WATER_BUCKET: &str = "minecraft:water_bucket";

/// The bucket item of a mob that a water bucket takes up, and the sound of it.
///
/// `ponytail:` a sulfur cube, which vanilla takes up with an empty bucket, stays. Upgrade
/// path: its row here once it holds its block.
fn bucket_of(kind: &str) -> Option<(String, &'static str)> {
    let sound = match kind {
        "cod" | "salmon" | "pufferfish" | "tropical_fish" => "item.bucket.fill_fish",
        "axolotl" => "item.bucket.fill_axolotl",
        "tadpole" => "item.bucket.fill_tadpole",
        _ => return None,
    };
    Some((format!("minecraft:{kind}_bucket"), sound))
}

impl State {
    /// Returns whether `target` went into the water bucket in the hand.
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
        self.sync_held(player);
        let selected = queued.unwrap_or_else(|| self.inventory(player).selected);
        let slot = match hand {
            Hand::Main => 36 + usize::from(selected),
            Hand::Off => 45,
        };
        let held = self.inventory(player).own.get(slot);
        let water = held
            .and_then(Option::as_ref)
            .is_some_and(|s| *s.kind.name == *WATER_BUCKET);
        let Some(e) = self.entities.all.get(&target).filter(|_| water) else {
            return false;
        };
        if self.members.get(&player) != Some(&e.world) {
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
        let (Some((item, sound)), Some((width, height, _))) = (bucket_of(kind), living_size(kind))
        else {
            return false;
        };
        let (world, position) = (e.world.clone(), e.position);
        if !self.reaches_box(player, position, width.into(), height.into()) {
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
        // In creative mode the water stays in the hand and the mob's bucket is added.
        if mode == GameMode::Creative {
            self.store_or_drop(player, filled);
        } else if let Some(held) = self.inventory(player).own.get_mut(slot) {
            *held = Some(filled);
        }
        self.bucket_deed(player, item);
        self.show_window(player);
        true
    }

    /// The item of a bucket with the entity `target` in it.
    fn filled(&self, target: EntityId, kind: &str, item: &str) -> Option<ItemStack> {
        let data = &self.inventories.data;
        let mut filled = ItemStack::new(data.table.get(item)?, 1)?;
        let e = self.entities.all.get(&target)?;
        let mob = Bucketed {
            nbt: e.kept.as_deref().map_or(&[], |k| k.nbt.as_slice()),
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
        let Some(id) = self.egg_mob(world, kind, *at, 0.0) else {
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
        if *kind == "axolotl" {
            let life = Life { age, love: 0 };
            if life.is_baby() {
                entity.grown_to(life);
            }
            entity.life = life;
        }
        if nbt.is_empty() {
            return;
        }
        entity.describe(format.appearance(kind, &nbt));
        entity.kept = Some(Box::new(Kept {
            nbt,
            passengers: Vec::new(),
        }));
    }
}
