//! The coat that a mob gets from the biome it appears in, as `getRandomRabbitVariant` of
//! 26.4.1.

use orewyn_shared::world::spawning::SpawnView;

use super::VanillaSpawning;

/// The numbers of `Rabbit.Variant`.
const BROWN: i32 = 0;
const WHITE: i32 = 1;
const BLACK: i32 = 2;
const SPLOTCHED: i32 = 3;
const GOLD: i32 = 4;
const SALT: i32 = 5;

impl VanillaSpawning {
    /// The coat of a rabbit at `pos`; `roll` is a random number.
    pub(super) fn rabbit_coat(&self, view: &dyn SpawnView, pos: [i32; 3], roll: u32) -> i32 {
        let biome = view.biome(pos);
        let in_tag = |tag: &str| {
            let members = self.data.all_biome_tags.get(tag);
            biome.is_some_and(|b| members.is_some_and(|m| m.contains(&b)))
        };
        let roll = roll % 100;
        if in_tag("spawns_white_rabbits") {
            if roll < 80 { WHITE } else { SPLOTCHED }
        } else if in_tag("spawns_gold_rabbits") {
            GOLD
        } else {
            match roll {
                0..50 => BROWN,
                50..90 => SALT,
                _ => BLACK,
            }
        }
    }
}
