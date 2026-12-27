//! What vanilla 26.4.1 draws for a new mob: its variant or colour, and whether it is a baby. The
//! variants of cows, pigs, chickens, wolves and frogs are those whose `spawn_conditions` hold in
//! the biome, as the data says.

use orewyn_shared::world::spawning::{Cycle, Group, Looks, SpawnView};
use orewyn_shared::world::tag::Tag;
use orewyn_shared::world::ticks::TickRandom;

use super::VanillaSpawning;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `Horse$Variant`.
const HORSES: [&str; 7] = [
    "white",
    "creamy",
    "chestnut",
    "brown",
    "black",
    "gray",
    "dark_brown",
];
const MARKINGS: [&str; 5] = ["none", "white", "white_field", "white_dots", "black_dots"];
const LLAMAS: [&str; 4] = ["creamy", "white", "brown", "gray"];
const PARROTS: [&str; 5] = ["red_blue", "blue", "green", "yellow_blue", "gray"];

/// `SheepColorSpawnRules`: the colours of a temperate, warm and cold biome with their weights
/// of 100. The last is the common one, one in 500 of which is pink instead.
const TEMPERATE: [(&str, i32); 5] = [
    ("black", 5),
    ("gray", 5),
    ("light_gray", 5),
    ("brown", 3),
    ("white", 82),
];
const WARM: [(&str, i32); 5] = [
    ("gray", 5),
    ("light_gray", 5),
    ("white", 5),
    ("black", 3),
    ("brown", 82),
];
const COLD: [(&str, i32); 5] = [
    ("light_gray", 5),
    ("gray", 5),
    ("white", 5),
    ("brown", 3),
    ("black", 82),
];

/// The chance of a type to be a baby when others of its group came before it; 0 for a type
/// that has none.
fn baby_chance(kind: &str) -> f32 {
    match kind {
        "rabbit" | "ocelot" | "polar_bear" => 1.0,
        "strider" => 0.5,
        "donkey" | "mule" | "skeleton_horse" | "zombie_horse" | "panda" => 0.2,
        "dolphin" => 0.1,
        "armadillo" | "bee" | "camel" | "cat" | "chicken" | "cow" | "frog" | "glow_squid"
        | "goat" | "horse" | "llama" | "mooshroom" | "pig" | "sheep" | "sniffer" | "squid"
        | "turtle" => 0.05,
        _ => 0.0,
    }
}

/// Keeps the random numbers of looks apart from those that place mobs, which stay vanilla's.
const SALT: u64 = 0x006c_6f6f_6b73;

/// The random number for the looks of the mob that the cycle puts at `feet`.
pub(super) fn roll(cycle: &Cycle<'_>, feet: [f64; 3]) -> u64 {
    let [x, y, z] = feet.map(f64::to_bits);
    let seed = cycle.seed.cast_unsigned();
    TickRandom::new(&[seed, cycle.tick, SALT, x, y, z]).next_u64()
}

fn name(value: &str) -> Tag {
    Tag::String(value.to_owned())
}

fn one_of(all: &[&str], random: &mut LegacyRandom) -> Option<Tag> {
    let bound = i32::try_from(all.len()).ok()?;
    let at = usize::try_from(random.next_int_bounded(bound)).ok()?;
    all.get(at).map(|v| name(v))
}

impl VanillaSpawning {
    pub(super) fn new_looks(
        &self,
        view: &dyn SpawnView,
        kind: &str,
        pos: [i32; 3],
        roll: u64,
        group: &mut Group,
    ) -> Looks {
        let mut random = LegacyRandom::new(roll.cast_signed());
        let keys = self.keys(view, kind, pos, &mut random, group);
        // A fox is a baby from the third of its group on; the others by chance after the first.
        let baby = match kind {
            "fox" => group.members >= 2,
            _ => group.members > 0 && random.next_float() < baby_chance(kind),
        };
        group.members += 1;
        Looks { keys, baby }
    }

    fn keys(
        &self,
        view: &dyn SpawnView,
        kind: &str,
        pos: [i32; 3],
        random: &mut LegacyRandom,
        group: &mut Group,
    ) -> Vec<(&'static str, Tag)> {
        let biome = view.biome(pos);
        let in_tag = |tag: &str| {
            let members = self.data.all_biome_tags.get(tag);
            biome.is_some_and(|b| members.is_some_and(|m| m.contains(&b)))
        };
        let shared = &mut group.shared;
        let (key, value) = match kind {
            "cow" | "pig" | "chicken" | "frog" => {
                ("variant", self.data.variants.pick(kind, biome, random))
            }
            // A pack of wolves, a herd of horses or llamas and a skulk of foxes share one.
            "wolf" => {
                let first = || self.data.variants.pick(kind, biome, random);
                ("variant", shared.clone().or_else(first))
            }
            "llama" => (
                "variant",
                shared.clone().or_else(|| one_of(&LLAMAS, random)),
            ),
            "horse" => ("color", shared.clone().or_else(|| one_of(&HORSES, random))),
            "rabbit" => {
                let first = || Some(name(rabbit(&in_tag, random)));
                ("variant", shared.clone().or_else(first))
            }
            "fox" => {
                let snow = in_tag("spawns_snow_foxes");
                let first = || Some(name(if snow { "snow" } else { "red" }));
                ("variant", shared.clone().or_else(first))
            }
            "parrot" => ("variant", one_of(&PARROTS, random)),
            "sheep" => ("color", Some(name(sheep(&in_tag, random)))),
            // ponytail: no local difficulty makes a larger one likelier; upgrade: #1278.
            "slime" | "magma_cube" => ("size", Some(Tag::Int(1 << random.next_int_bounded(3)))),
            _ => return Vec::new(),
        };
        if matches!(kind, "wolf" | "llama" | "horse" | "rabbit" | "fox") {
            shared.clone_from(&value);
        }
        let mut keys: Vec<_> = value.map(|v| (key, v)).into_iter().collect();
        if kind == "horse" {
            keys.extend(one_of(&MARKINGS, random).map(|v| ("markings", v)));
        }
        keys
    }
}

/// The variant of a new rabbit, by its biome.
fn rabbit(in_tag: &dyn Fn(&str) -> bool, random: &mut LegacyRandom) -> &'static str {
    let roll = random.next_int_bounded(100);
    if in_tag("spawns_white_rabbits") {
        if roll < 80 {
            "white"
        } else {
            "white_splotched"
        }
    } else if in_tag("spawns_gold_rabbits") {
        "gold"
    } else {
        match roll {
            ..50 => "brown",
            50..90 => "salt",
            _ => "black",
        }
    }
}

fn sheep(in_tag: &dyn Fn(&str) -> bool, random: &mut LegacyRandom) -> &'static str {
    let colours = if in_tag("spawns_warm_variant_farm_animals") {
        &WARM
    } else if in_tag("spawns_cold_variant_farm_animals") {
        &COLD
    } else {
        &TEMPERATE
    };
    let mut roll = random.next_int_bounded(100);
    for (i, &(colour, weight)) in colours.iter().enumerate() {
        if roll < weight {
            let common = i + 1 == colours.len();
            return if common && random.next_int_bounded(500) == 0 {
                "pink"
            } else {
                colour
            };
        }
        roll -= weight;
    }
    "white"
}
