//! `test:herd`: the mobs of a world as a WebAssembly plugin. A cow walks ahead for as long as
//! the block below it is solid; a wolf walks so too, unless it sits. The mind of a sheep traps while a player holds a stick, and paints it by what it is told of
//! colours: see [`Painter`]. Husks spawn by
//! themselves at night in the plains, and bats and glow squid in the dark there. A horse, a strider and a happy ghast stay where they are and can be ridden; a horse or
//! another mount throws off a rider who holds a stick. A skeleton does what the item in the
//! player's hand says: see [`Hunter`]. Bats, cats, creepers, pandas, pigs and pufferfish change
//! their looks: see [`Dresser`]. A fox takes poses and uses up what it holds: see [`Fox`]. A horse, a donkey and a cow eat golden carrots; a horse in love has a mule
//! with a donkey in love, and names a cow as its mate with no baby: see [`Mare`]. A goat carries items and answers clicks, and spawns with a helmet: see
//! [`Porter`]. Beef heals a tamed wolf, and a wild one does not eat it. Cod or salmon tame a cat and win the trust of an ocelot, which stays where it is.
//! A donkey is tamed by riding and has values of its own: see [`Bronco`]. A horse wears iron
//! horse armour, a donkey takes a chest of 5 columns, and a llama wears a red carpet and takes a
//! chest of the strength that its mind gives it: see [`Pack`]. An axolotl swims, plays dead and
//! breeds on buckets of tropical fish: see [`Axolotl`]. An allay fetches for a player, dances and
//! makes another: see [`Fetcher`]. A drowned swims, wades and throws a trident: see [`Drowned`]. A
//! zombie turns into a drowned: see [`Changeling`]. A copper golem keeps what the plugin puts in its
//! hand and shows that it weathered: see [`Golem`]. An iron golem swings and offers a poppy: see
//! [`Ironclad`]. A parrot flies: see [`Parrot`]. A strider walks over lava: see [`Strider`]. A
//! dolphin swims and leaps: see [`Dolphin`]. A camel sits and stands: see [`Camel`]. Spiders and
//! cave spiders run south, into any wall in the way: see [`Climber`]. Guardians, turtles, frogs,
//! tadpoles and nautiluses swim: see [`Swimmer`]. An ender dragon hovers and flies: see
//! [`Dragon`]. Ghasts, phantoms, vexes, blazes, breezes and the Wither fly: see [`Aviator`].

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod aviator;
mod axolotl;
mod bronco;
mod camel;
mod changeling;
mod climber;
mod cross;
mod dolphin;
mod dragon;
mod dresser;
mod drowned;
mod fetcher;
mod flapper;
mod fox;
mod golem;
mod hunter;
mod ironclad;
mod pack;
mod painter;
mod parrot;
mod porter;
mod strider;
mod swimmer;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::db::{decode, encode};
use orewyn::chunks::mobs::{
    ANY_CLICK, BodyArmor, Breeding, Brushing, GearSlot, Healing, ListedMob, MobAction, MobBatch,
    MobHealth, MobMind, MobRules, MobSenses, MobType, MobWorld, Mount, Repair, Shearing, SpawnGear,
    SpawnList, SpawnPlace, Taming, Worn,
};
use orewyn::chunks::physics::Drive;
use orewyn::chunks::spawning::Category;
use orewyn::mob_provider::{Minds, spawns, types};
use orewyn::prelude::{Ctx, Decisions, PlayerDamage};
use orewyn::world::host::types::handles::WorldHandle;

use aviator::Aviator;
use axolotl::Axolotl;
use bronco::Bronco;
use camel::Camel;
use changeling::Changeling;
use climber::Climber;
use cross::{Mare, eats};
use dolphin::Dolphin;
use dragon::Dragon;
use dresser::Dresser;
use drowned::Drowned;
use fetcher::Fetcher;
use flapper::Flapper;
use fox::Fox;
use golem::Golem;
use hunter::Hunter;
use ironclad::Ironclad;
use pack::Pack;
use painter::Painter;
use parrot::Parrot;
use porter::Porter;
use strider::Strider;
use swimmer::Swimmer;

#[derive(Debug)]
struct Walker {
    /// A sheep, whose mind a stick breaks.
    fragile: bool,
    /// A mount, which stays where it is.
    still: bool,
}

impl MobMind for Walker {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let stick = Some("minecraft:stick");
        let shown = senses.players.iter().any(|p| p.held[0].as_deref() == stick);
        assert!(!(self.fragile && shown), "the sheep saw a stick");
        let bucks = (senses.players.iter())
            .any(|p| p.held[0].as_deref() == stick && senses.riders.contains(&p.id));
        let [x, y, z] = senses.feet.into();
        let below = [floor(x), floor(y) - 1, floor(z)];
        MobAction {
            drive: Drive {
                side: 0.0,
                ahead: if !self.still && !senses.sitting && world.solid(below.into()) {
                    0.25
                } else {
                    0.0
                },
                speed: 0.2,
                jump: false,
                floats: false,
                flight: None,
            },
            throws: bucks,
            ..MobAction::facing(0.0)
        }
    }
}

/// What always tames a wolf and a cat, and always wins the trust of an ocelot.
fn taming(kind: &str) -> Option<Taming> {
    let items: &[&str] = match kind {
        "wolf" => &["minecraft:bone"],
        "cat" | "ocelot" => &["minecraft:cod", "minecraft:salmon"],
        _ => return None,
    };
    Some(Taming {
        items: items.iter().map(|item| (*item).to_string()).collect(),
        one_in: 1,
        trusts: kind == "ocelot",
    })
}

/// A sheep gives a pumpkin, and a goat what it wears on its head.
fn shearing(kind: &str) -> Option<Shearing> {
    let worn = (kind == "goat").then_some(Worn {
        slot: GearSlot::Head,
        item: None,
    });
    (kind == "sheep" || kind == "goat").then(|| Shearing {
        table: "minecraft:shearing/snow_golem".to_string(),
        becomes: None,
        worn,
    })
}

/// A wolf that one bone always tames and that wears wolf armor, a sheep that gives a pumpkin to shears, and a goat
/// that every time spawns with a helmet.
fn rules(kind: &str) -> MobRules {
    MobRules {
        taming: taming(kind),
        breeding: (kind == "allay" || !eats(kind).is_empty()).then_some(Breeding {
            love: 600,
            rest: 6_000,
            growth: 24_000,
            experience: [1, 7],
            item: (kind == "sniffer").then(|| "minecraft:sniffer_egg".to_string()),
        }),
        shearing: shearing(kind),
        brushing: (kind == "goat").then(|| Brushing {
            item: "minecraft:flint".to_string(),
            sound: String::new(),
            wear: 64,
        }),
        gear: (kind == "goat")
            .then(|| SpawnGear {
                slot: GearSlot::Head,
                item: "minecraft:iron_helmet".to_string(),
                one_in: 1,
            })
            .into_iter()
            .collect(),
        wild_young: matches!(kind, "horse" | "donkey" | "mule"),
        healing: (kind == "wolf")
            .then(|| Healing {
                item: "minecraft:beef".to_string(),
                health: 6,
            })
            .into_iter()
            .collect(),
        tamed_food: kind == "wolf",
        armor: (kind == "wolf").then(|| BodyArmor {
            items: Vec::from(["minecraft:wolf_armor".to_string()]),
            repairs: Vec::from([Repair {
                item: "minecraft:armadillo_scute".to_string(),
                durability: 8,
                sound: "item.wolf_armor.repair".to_string(),
            }]),
        }),
        ..MobRules::default()
    }
}

/// The names that a goat has in a list of its type.
fn of_goats(kind: &str, names: &[&str]) -> Vec<String> {
    if kind != "goat" {
        return Vec::new();
    }
    names.iter().map(|name| (*name).to_string()).collect()
}

/// A horse for two, a strider that a fungus steers, and a happy ghast that flies.
fn mount(kind: &str) -> Option<Mount> {
    let ridden = |seats, saddle: &str| Mount {
        seats,
        saddle: Some(saddle.to_string()),
        speed: 0.2,
        jump: 0.7,
        ..Mount::default()
    };
    match kind {
        "horse" => Some(Mount {
            wears: Vec::from(["minecraft:iron_horse_armor".to_string()]),
            ..ridden(2, "minecraft:saddle")
        }),
        "llama" => Some(Mount {
            seats: 1,
            wears: Vec::from(["minecraft:red_carpet".to_string()]),
            chest: 5,
            ..Mount::default()
        }),
        "camel" => Some(Mount {
            speed: 0.09,
            jump: 0.42,
            dashes: true,
            ..ridden(2, "minecraft:saddle")
        }),
        "donkey" => Some(Mount {
            chest: 5,
            breaks_in: true,
            ..ridden(1, "minecraft:saddle")
        }),
        "strider" => Some(Mount {
            steer: Some("minecraft:warped_fungus_on_a_stick".to_string()),
            ..ridden(1, "minecraft:saddle")
        }),
        "happy_ghast" => Some(Mount {
            flight: Some(0.05),
            ..ridden(4, "minecraft:green_harness")
        }),
        _ => None,
    }
}

/// `f64::floor`, which `no_std` has not.
#[allow(clippy::cast_possible_truncation)]
fn floor(v: f64) -> i32 {
    let whole = v as i32;
    if f64::from(whole) > v {
        whole - 1
    } else {
        whole
    }
}

#[orewyn::plugin]
#[derive(Default)]
struct Herd {
    minds: Minds,
}

#[orewyn::handlers]
impl Herd {
    /// Says which mob hurts a player, so that the test can name it in a command.
    #[orewyn::on("orewyn:player/damage")]
    fn hurt(&mut self, ctx: &mut Ctx, e: &PlayerDamage) -> Decisions<PlayerDamage> {
        if let Some(mob) = &e.attacker_mob {
            ctx.info(format!(
                "hurt by {} {} {:032x}",
                mob.kind, e.kind, mob.uuid.0
            ));
        }
        Decisions::new()
    }
}

#[orewyn::provides("orewyn:mobs/api@0.1")]
impl Herd {
    fn types(&mut self, ctx: &mut Ctx, _world: WorldHandle) -> Result<Vec<u8>, String> {
        // A provider may have switches of its own, so it must see what runs at load.
        if !ctx.running_plugins().iter().any(|id| id == "test:herd") {
            return Err("test:herd does not see itself run".to_string());
        }
        let kind = |name: &str| MobType {
            kind: name.to_string(),
            health: Some(MobHealth {
                wild: 10.0,
                tamed: 10.0,
            }),
            eats: eats(name),
            leashes: true,
            rules: rules(name),
            wants: of_goats(name, &["minecraft:emerald"]),
            clicks: if name == "allay" {
                Vec::from([ANY_CLICK.to_string()])
            } else {
                of_goats(
                    name,
                    &[
                        "minecraft:carrot",
                        "minecraft:glass_bottle",
                        "minecraft:stick",
                    ],
                )
            },
            mount: mount(name),
            ..MobType::default()
        };
        let kinds = [
            "allay",
            "axolotl",
            "camel",
            "cow",
            "dolphin",
            "sheep",
            "breeze",
            "phantom",
            "skeleton",
            "bee",
            "creaking",
            "wolf",
            "creeper",
            "fox",
            "cat",
            "ocelot",
            "parrot",
            "pig",
            "goat",
            "horse",
            "strider",
            "happy_ghast",
            "bat",
            "glow_squid",
            "panda",
            "sniffer",
            "enderman",
            "donkey",
            "mule",
            "llama",
            "pufferfish",
            "zombie",
            "copper_golem",
            "iron_golem",
            "drowned",
            "giant",
            "frostbite",
            "vindicator",
            "pillager",
            "evoker",
            "witch",
            "piglin",
            "spider",
            "cave_spider",
            "guardian",
            "elder_guardian",
            "turtle",
            "frog",
            "tadpole",
            "nautilus",
            "zombie_nautilus",
        ];
        // With health, the fire immune types of vanilla can be hurt.
        let fire_immune = [
            "blaze",
            "ender_dragon",
            "ghast",
            "magma_cube",
            "shulker",
            "vex",
            "warden",
            "wither",
            "wither_skeleton",
            "zoglin",
            "zombified_piglin",
        ];
        let all: Vec<_> = kinds
            .iter()
            .chain(&fire_immune)
            .copied()
            .map(kind)
            .collect();
        Ok(types(&all))
    }

    fn spawns(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        let listed = |kind: &str, weight| ListedMob {
            kind: kind.to_string(),
            weight,
            group: (4, 4),
        };
        let plains = |category, kind: &str| SpawnList {
            place: SpawnPlace::Biome("minecraft:plains".to_string()),
            category,
            mobs: Vec::from([listed(kind, 1)]),
        };
        Ok(spawns(&[
            plains(Category::Monster, "husk"),
            // These two appear in the dark alone: under the ground, or in water there.
            plains(Category::Ambient, "bat"),
            plains(Category::UndergroundWaterCreature, "glow_squid"),
        ]))
    }

    fn think(
        &mut self,
        ctx: &mut Ctx,
        world: WorldHandle,
        mobs: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let batch: MobBatch = decode(&mobs).ok_or("the mobs are not valid")?;
        golem::hands(ctx, &batch).map_err(|e| e.to_string())?;
        let answers = self.minds.think_batch(world, &batch, |kind, _seed| {
            if let Some(dresser) = Dresser::new(kind) {
                if kind == "bat" {
                    return Some(Box::new(Flapper::new(dresser)));
                }
                return Some(Box::new(dresser) as Box<dyn MobMind>);
            }
            if let Some(aviator) = Aviator::new(kind) {
                return Some(Box::new(aviator) as Box<dyn MobMind>);
            }
            if let Some(swimmer) = Swimmer::new(kind) {
                return Some(Box::new(swimmer) as Box<dyn MobMind>);
            }
            Some(match kind {
                "allay" => Box::new(Fetcher::default()),
                "camel" => Box::new(Camel),
                "axolotl" => Box::new(Axolotl),
                "dolphin" => Box::new(Dolphin),
                "ender_dragon" => Box::new(Dragon),
                "drowned" => Box::new(Drowned::default()),
                "horse" => Box::new(Mare(Walker {
                    fragile: false,
                    still: true,
                })),
                "skeleton" => Box::new(Hunter::default()) as Box<dyn MobMind>,
                "fox" => Box::new(Fox::default()),
                "goat" => Box::new(Porter::default()),
                "donkey" => Box::new(Bronco),
                "llama" => Box::new(Pack),
                "zombie" => Box::new(Changeling),
                "copper_golem" => Box::new(Golem),
                "iron_golem" => Box::<Ironclad>::default(),
                "parrot" => Box::new(Parrot::default()),
                "strider" => Box::<Strider>::default(),
                "spider" | "cave_spider" => Box::new(Climber),
                "sheep" => Box::new(Painter(Walker {
                    fragile: true,
                    still: false,
                })),
                _ => Box::new(Walker {
                    fragile: false,
                    still: mount(kind).is_some() || kind == "ocelot",
                }),
            })
        });
        Ok(encode(&answers))
    }
}
