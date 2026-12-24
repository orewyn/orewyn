//! 3818: arrows move their potion into their stack, and the particle and potion of an
//! area effect cloud become compounds.

mod particle;

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound_at, is_id, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

/// Runs before the item components, which read what this step moves into stacks.
pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3818, "arrow potions and cloud particles")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:arrow") {
        arrow(c);
    } else if is_id(c, "minecraft:area_effect_cloud") {
        if let Some(particle) = str_at(c, "Particle").map(particle::unflatten) {
            c.insert("Particle", particle);
        }
        cloud_potion(c);
    }
    Ok(())
}

fn arrow(c: &mut NbtCompound) {
    let moved: Vec<(&str, Nbt)> = [
        ("Potion", "Potion"),
        ("custom_potion_effects", "custom_potion_effects"),
        ("Color", "CustomPotionColor"),
    ]
    .into_iter()
    .filter_map(|(from, to)| Some((to, c.remove(from)?)))
    .collect();
    if moved.is_empty() || compound_at(c, "item").is_none() {
        return;
    }
    if let Some(Nbt::Compound(item)) = c.get_mut("item") {
        let mut tag = compound_at(item, "tag").cloned().unwrap_or_default();
        for (key, value) in moved {
            tag.insert(key, value);
        }
        item.insert("tag", Nbt::Compound(tag));
    }
}

fn cloud_potion(c: &mut NbtCompound) {
    let mut contents = NbtCompound::new();
    for (from, to) in [
        ("Color", "custom_color"),
        ("effects", "custom_effects"),
        ("Potion", "potion"),
    ] {
        if let Some(value) = c.remove(from) {
            contents.insert(to, value);
        }
    }
    if contents.iter().next().is_some() {
        c.insert("potion_contents", Nbt::Compound(contents));
    }
}
