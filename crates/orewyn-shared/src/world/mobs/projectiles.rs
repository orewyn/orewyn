//! The projectiles that the mind of a mob can turn away from it
//! ([ADR-3182](../../../../../docs/adr/ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md)).

use alloc::string::String;
use alloc::vec::Vec;

use super::MAX_TYPE_ITEMS;
use crate::world::db::Wire;

/// The entity types that fly at a mob, without `minecraft:`.
const PROJECTILES: [&str; 19] = [
    "arrow",
    "breeze_wind_charge",
    "dragon_fireball",
    "egg",
    "ender_pearl",
    "experience_bottle",
    "fireball",
    "firework_rocket",
    "ice_ball",
    "lingering_potion",
    "llama_spit",
    "shulker_bullet",
    "small_fireball",
    "snowball",
    "spectral_arrow",
    "splash_potion",
    "trident",
    "wind_charge",
    "wither_skull",
];

/// The longest name of a sound.
const LONGEST: usize = 256;

/// The projectiles that a mob throws back before they hit it, as a breeze does.
/// One flies back at half its speed, and the mob takes no hit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThrowBack {
    /// Their entity types, such as `arrow`, with or without `minecraft:`.
    pub projectiles: Vec<String>,
    /// The sound of it, as `entity.breeze.deflect`. Empty for none.
    pub sound: String,
}

impl ThrowBack {
    /// The set of its projectiles. `None` when the core does not take it: the list is not
    /// one of [`projectile_set`], or the sound is over 256 bytes.
    #[must_use]
    pub fn set(&self) -> Option<u32> {
        let fits = self.sound.len() <= LONGEST;
        projectile_set(&self.projectiles).filter(|_| fits)
    }
}

impl Wire for ThrowBack {
    fn put(&self, out: &mut Vec<u8>) {
        self.projectiles.put(out);
        self.sound.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            projectiles: Wire::take(input)?,
            sound: Wire::take(input)?,
        })
    }
}

/// The bit of the projectile type `name`, with or without `minecraft:`, in a set of them.
/// `None` for a type that is no projectile.
#[must_use]
pub fn projectile_bit(name: &str) -> Option<u32> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let at = PROJECTILES.iter().position(|p| *p == name)?;
    Some(1 << at)
}

/// The set of the projectile types of `names`. `None` when the core does not take the
/// list: it has a name that is no projectile, or more than [`MAX_TYPE_ITEMS`] names.
#[must_use]
pub fn projectile_set(names: &[String]) -> Option<u32> {
    if names.len() > MAX_TYPE_ITEMS {
        return None;
    }
    names
        .iter()
        .try_fold(0, |set, name| Some(set | projectile_bit(name)?))
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use alloc::vec;

    use super::*;

    #[test]
    fn a_set_takes_projectiles_by_either_name() {
        let names = ["arrow", "minecraft:trident"].map(ToString::to_string);
        let both = projectile_bit("arrow").unwrap_or(0) | projectile_bit("trident").unwrap_or(0);
        assert_eq!(projectile_set(&names), Some(both));
        assert_eq!(projectile_set(&[]), Some(0));
    }

    #[test]
    fn a_set_refuses_what_is_no_projectile_and_a_long_list() {
        let cow = ["arrow", "cow"].map(ToString::to_string);
        assert_eq!(projectile_set(&cow), None);
        let long: Vec<_> = vec!["arrow".to_string(); MAX_TYPE_ITEMS + 1];
        assert_eq!(projectile_set(&long), None);
    }
}
