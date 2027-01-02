//! `test:stock`: bodies for the mobs of a world and minds that walk nowhere on their own, so that a mob
//! stays where it is unless something calls it: see [`mind`]. The health, food and rules are those of vanilla, for the tests of what the core does
//! to a body. With `animals = true` in its `config.toml`, sheep appear in the plains and
//! rabbits in the snowy plains. With `outposts = true`, pillager outposts list pillagers. With
//! `monsters = true`, zombies appear in the plains and none in ancient cities.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod mind;

use mind::{Habit, Mind};

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::mobs::{
    Breeding, Brushing, Grazing, Laying, ListedMob, MobHealth, MobMind, MobRules, MobType, Monster,
    Shearing, SpawnList, SpawnPlace, Taming,
};
use orewyn::chunks::spawning::Category;
use orewyn::mob_provider::{Minds, spawns, types};
use orewyn::prelude::Ctx;
use orewyn::world::host::types::handles::WorldHandle;

const SEEDS: &[&str] = &[
    "wheat_seeds",
    "melon_seeds",
    "pumpkin_seeds",
    "beetroot_seeds",
    "torchflower_seeds",
    "pitcher_pod",
];

/// A type, its health and what it eats.
const ANIMALS: &[(&str, f32, &[&str])] = &[
    ("armadillo", 12.0, &["spider_eye"]),
    ("bee", 10.0, &["dandelion", "poppy"]),
    ("chicken", 4.0, SEEDS),
    ("cow", 10.0, &["wheat"]),
    ("goat", 10.0, &["wheat"]),
    ("mooshroom", 10.0, &["wheat"]),
    ("pig", 10.0, &["carrot", "potato", "beetroot"]),
    ("rabbit", 3.0, &["carrot", "golden_carrot", "dandelion"]),
    ("sheep", 8.0, &["wheat"]),
    ("wolf", 8.0, &[]),
    ("creeper", 20.0, &[]),
    ("zombie", 20.0, &[]),
    ("slime", 1.0, &[]),
    ("magma_cube", 1.0, &[]),
    ("sulfur_cube", 1.0, &[]),
    ("cod", 3.0, &[]),
    ("salmon", 3.0, &[]),
    ("pufferfish", 3.0, &[]),
    ("tropical_fish", 3.0, &[]),
    ("squid", 10.0, &[]),
    ("glow_squid", 10.0, &[]),
];

fn named(item: &str) -> String {
    ["minecraft:", item].concat()
}

fn monster(kind: &str) -> Option<Monster> {
    let (follow_range, armor, experience) = match kind {
        "creeper" => (16.0, 0.0, [5, 5]),
        "zombie" => (35.0, 2.0, [5, 12]),
        "slime" | "magma_cube" => (16.0, 0.0, [1, 1]),
        _ => return None,
    };
    Some(Monster {
        follow_range,
        armor,
        experience,
        burns: kind == "zombie",
        alerts: kind == "zombie",
        undead: false,
    })
}

fn rules(kind: &str, eats: bool) -> MobRules {
    let lays = match kind {
        "chicken" => Some(("chicken_lay", "entity.chicken.egg")),
        "armadillo" => Some(("armadillo_shed", "entity.armadillo.scute_drop")),
        _ => None,
    };
    MobRules {
        breeding: (eats || kind == "wolf").then_some(Breeding {
            love: 600,
            rest: 6_000,
            growth: 24_000,
            experience: [1, 7],
            item: None,
        }),
        taming: (kind == "wolf").then(|| Taming {
            items: Vec::from([named("bone")]),
            one_in: 3,
            trusts: false,
        }),
        shearing: matches!(kind, "sheep" | "mooshroom").then(|| Shearing {
            table: ["minecraft:shearing/", kind].concat(),
            becomes: (kind == "mooshroom").then(|| "cow".to_string()),
            worn: None,
        }),
        brushing: (kind == "armadillo").then(|| Brushing {
            item: named("armadillo_scute"),
            sound: "entity.armadillo.brush".to_string(),
            wear: 16,
        }),
        grazing: (kind == "sheep").then_some(Grazing {
            plants: true,
            turf: true,
            growth: 60,
            regrows: true,
        }),
        laying: lays.map(|(table, sound)| Laying {
            table: ["minecraft:gameplay/", table].concat(),
            sound: sound.to_string(),
        }),
        ..MobRules::default()
    }
}

#[orewyn::plugin]
#[derive(Default)]
struct Stock {
    minds: Minds,
    animals: bool,
    outposts: bool,
    monsters: bool,
}

#[orewyn::handlers]
impl Stock {}

#[orewyn::provides("orewyn:mobs/api@0.1")]
impl Stock {
    fn types(&mut self, ctx: &mut Ctx, _world: WorldHandle) -> Result<Vec<u8>, String> {
        self.animals = ctx.setting_as("animals") == Some(true);
        self.outposts = ctx.setting_as("outposts") == Some(true);
        self.monsters = ctx.setting_as("monsters") == Some(true);
        let all: Vec<MobType> = ANIMALS
            .iter()
            .map(|&(kind, health, eats)| MobType {
                kind: kind.to_string(),
                health: Some(MobHealth {
                    wild: health,
                    tamed: if kind == "wolf" { 40.0 } else { health },
                }),
                eats: eats.iter().copied().map(named).collect(),
                bite: (kind == "wolf").then_some(4.0),
                monster: monster(kind),
                leashes: monster(kind).is_none(),
                swells: kind == "creeper",
                rules: rules(kind, !eats.is_empty()),
                ..MobType::default()
            })
            .collect();
        Ok(types(&all))
    }

    fn spawns(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        let list = |biome, kind: &str, weight| SpawnList {
            place: SpawnPlace::Biome(named(biome)),
            category: Category::Creature,
            mobs: Vec::from([ListedMob {
                kind: kind.to_string(),
                weight,
                group: (4, 4),
            }]),
        };
        let mut all = Vec::new();
        if self.animals {
            all.push(list("plains", "sheep", 12));
            all.push(list("snowy_plains", "rabbit", 10));
        }
        if self.outposts {
            let mut outpost = list("plains", "pillager", 1);
            outpost.category = Category::Monster;
            outpost.place = SpawnPlace::Structure {
                id: named("pillager_outpost"),
                within_pieces: false,
            };
            all.push(outpost);
        }
        if self.monsters {
            let mut plains = list("plains", "zombie", 100);
            plains.category = Category::Monster;
            all.push(plains);
            let mut city = list("plains", "zombie", 0);
            city.category = Category::Monster;
            city.place = SpawnPlace::Structure {
                id: named("ancient_city"),
                within_pieces: false,
            };
            city.mobs.clear();
            all.push(city);
        }
        Ok(spawns(&all))
    }

    fn think(&mut self, world: WorldHandle, mobs: Vec<u8>) -> Result<Vec<u8>, String> {
        self.minds.think(world, &mobs, |kind, _| {
            let habit = match kind {
                "sheep" => Habit::Grazes(0),
                "creeper" => Habit::Fuse(0),
                "zombie" => Habit::Breaches(0),
                "armadillo" => Habit::Curls(0),
                "squid" | "glow_squid" => Habit::Strokes(0),
                "bee" | "chicken" | "cow" | "goat" | "mooshroom" | "pig" | "rabbit" | "wolf" => {
                    Habit::Idle
                }
                _ => return None,
            };
            Some(Box::new(Mind {
                habit,
                food: (kind == "cow").then_some("minecraft:wheat"),
                bites: kind == "wolf",
                hovers: kind == "bee",
            }) as Box<dyn MobMind>)
        })
    }
}
