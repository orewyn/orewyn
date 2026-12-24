//! Vanilla's `MobBucketItem`: a bucket with a mob pours water and lets the mob out.

use orewyn_shared::world::behaviour::{Effect, Vary};

use super::bucket::Done;
use crate::vanilla::blocks::level::World;

/// The mob in a bucket and the sound of letting it out (`MobBucketItem`).
pub(super) fn mob_of(item: &str) -> Option<(&'static str, &'static str)> {
    const FISH: &str = "item.bucket.empty_fish";
    Some(
        match item.strip_prefix("minecraft:")?.strip_suffix("_bucket")? {
            "cod" => ("cod", FISH),
            "salmon" => ("salmon", FISH),
            "pufferfish" => ("pufferfish", FISH),
            "tropical_fish" => ("tropical_fish", FISH),
            "axolotl" => ("axolotl", "item.bucket.empty_axolotl"),
            "tadpole" => ("tadpole", "item.bucket.empty_tadpole"),
            "sulfur_cube" => ("sulfur_cube", "item.bucket.empty_sulfur_cube"),
            _ => return None,
        },
    )
}

/// Lets the mob of `item` out where its water went, even where the water boiled away.
///
/// ponytail: the mob takes no variant, name or health from the item. Upgrade path: the item
/// components of entities (#680).
pub(super) fn release(w: &World<'_>, item: &str, mut done: Done) -> Done {
    if let Some((kind, sound)) = mob_of(item) {
        done.mob = Some(kind);
        if !w.view.ultrawarm() {
            let sound = w.data.sounds.named(sound, 1.0, (1.0, Vary::No));
            done.effects = sound.map(Effect::Sound).into_iter().collect();
        }
    }
    done
}
