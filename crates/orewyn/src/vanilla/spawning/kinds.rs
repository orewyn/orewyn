//! What the classes of the server say about each mob type beyond its data: its spawn rule,
//! how many appear together, and whether it goes when players are far.

use super::Category;

/// The extra rule of `SpawnPlacements` for a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// No rule beyond the placement.
    Any,
    /// Stands on a block that it may spawn on.
    Ground,
    /// An animal: on a block of its tag, in bright light.
    Bright(&'static str),
    /// On a block of its tag, in any light.
    On(&'static str),
    PolarBear,
    SkeletonHorse,
    Monster,
    SurfaceMonster,
    ColdMonster,
    /// Water near the surface, from this far below the sea to this far below it.
    Water(i32, i32),
    TropicalFish,
    Drowned,
    Guardian,
    GlowSquid,
    Turtle,
    Ocelot,
    Bat,
    Ghast,
    Slime,
    /// Under a lava surface with air above.
    Strider,
    /// Not on nether wart blocks.
    NotOnWart,
    /// With no player within five blocks.
    AwayFromPlayers,
    Patrol,
}

/// Where a type appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Ground,
    Water,
    Lava,
    Anywhere,
}

/// What `checkSpawnRules` of the mob itself asks: how it likes the light and ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Likes {
    Anything,
    /// Monsters keep to the dark.
    Dark,
    /// Animals stand on grass or in the light.
    Grass,
    Mycelium,
    /// Ocelots: grass or leaves at sea level or above.
    Jungle,
    /// Silverfish keep to the dark too, but like any block that they can hide in.
    HostBlock,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Traits {
    pub rule: Rule,
    pub placement: Placement,
    pub likes: Likes,
    /// The most that one attempt of the cycle spawns.
    pub cluster: u32,
    /// Whether it may appear in a space with liquid in it.
    pub liquid: bool,
    /// The age from which it despawns far from players; `None` for never.
    removed_from: Option<u32>,
}

impl Traits {
    pub(super) fn removable(&self, age: u32) -> bool {
        self.removed_from.is_some_and(|from| age > from)
    }

    /// The traits of a type, by its name without `minecraft:`.
    pub(super) fn of(name: &str, category: Category) -> Self {
        let placement = placement(name);
        let water = placement != Placement::Ground && placement != Placement::Anywhere;
        Self {
            rule: rule(name, category),
            placement,
            likes: likes(name, category),
            cluster: cluster(name),
            liquid: water || matches!(name, "ravager"),
            removed_from: removed_from(name, category),
        }
    }
}

fn placement(name: &str) -> Placement {
    match name {
        "axolotl" | "cod" | "dolphin" | "drowned" | "guardian" | "elder_guardian"
        | "pufferfish" | "salmon" | "squid" | "tropical_fish" | "glow_squid" | "nautilus" => {
            Placement::Water
        }
        "strider" => Placement::Lava,
        "evoker" | "fox" | "illusioner" | "panda" | "phantom" | "shulker" | "trader_llama"
        | "vex" | "vindicator" | "warden" => Placement::Anywhere,
        // Types that `SpawnPlacements` does not list have no restriction.
        "allay" | "bee" | "sniffer" | "tadpole" | "piglin_brute" | "zombie_nautilus" => {
            Placement::Anywhere
        }
        _ => Placement::Ground,
    }
}

fn rule(name: &str, category: Category) -> Rule {
    match name {
        // Not listed by `SpawnPlacements`.
        "allay" | "bee" | "sniffer" | "tadpole" | "piglin_brute" | "zombie_nautilus" => Rule::Any,
        "armadillo" => Rule::Bright("armadillo_spawnable_on"),
        "camel" => Rule::Bright("camels_spawnable_on"),
        "fox" => Rule::Bright("foxes_spawnable_on"),
        "frog" => Rule::Bright("frogs_spawnable_on"),
        "goat" => Rule::Bright("goats_spawnable_on"),
        "mooshroom" => Rule::Bright("mooshrooms_spawnable_on"),
        "parrot" => Rule::Bright("parrots_spawnable_on"),
        "rabbit" => Rule::Bright("rabbits_spawnable_on"),
        "wolf" => Rule::Bright("wolves_spawnable_on"),
        "cat" | "chicken" | "cow" | "donkey" | "happy_ghast" | "horse" | "llama" | "mule"
        | "panda" | "pig" | "sheep" | "trader_llama" => Rule::Bright("animals_spawnable_on"),
        "axolotl" => Rule::On("axolotls_spawnable_on"),
        "polar_bear" => Rule::PolarBear,
        "skeleton_horse" => Rule::SkeletonHorse,
        "cod" | "dolphin" | "pufferfish" | "salmon" | "squid" => Rule::Water(13, 0),
        "nautilus" => Rule::Water(25, 5),
        "tropical_fish" => Rule::TropicalFish,
        "drowned" => Rule::Drowned,
        "guardian" | "elder_guardian" => Rule::Guardian,
        "glow_squid" => Rule::GlowSquid,
        "turtle" => Rule::Turtle,
        "ocelot" => Rule::Ocelot,
        "bat" => Rule::Bat,
        "ghast" => Rule::Ghast,
        "slime" => Rule::Slime,
        "strider" => Rule::Strider,
        "hoglin" | "piglin" | "zombified_piglin" => Rule::NotOnWart,
        "endermite" | "silverfish" => Rule::AwayFromPlayers,
        "pillager" => Rule::Patrol,
        "husk" | "parched" | "camel_husk" => Rule::SurfaceMonster,
        "stray" | "frostbite" => Rule::ColdMonster,
        "blaze" | "breeze" | "zoglin" | "iron_golem" | "snow_golem" | "villager"
        | "wandering_trader" | "shulker" | "ender_dragon" | "phantom" => Rule::Ground,
        _ if category == Category::Monster && !matches!(name, "magma_cube" | "sulfur_cube") => {
            Rule::Monster
        }
        _ => Rule::Any,
    }
}

fn likes(name: &str, category: Category) -> Likes {
    match name {
        "mooshroom" => Likes::Mycelium,
        "ocelot" => Likes::Jungle,
        "silverfish" => Likes::HostBlock,
        // Animals by their class, whatever their category.
        "zombie_horse" => Likes::Grass,
        "enderman" | "creaking" | "pillager" | "warden" | "ghast" | "slime" | "magma_cube"
        | "sulfur_cube" | "phantom" | "hoglin" | "shulker" | "happy_ghast" | "bee"
        | "wandering_trader" | "strider" | "turtle" | "guardian" | "elder_guardian"
        | "zombie_nautilus" | "piglin_brute" => Likes::Anything,
        _ if category == Category::Monster => Likes::Dark,
        _ if category == Category::Creature => Likes::Grass,
        _ => Likes::Anything,
    }
}

fn cluster(name: &str) -> u32 {
    match name {
        "ghast" | "happy_ghast" | "pillager" => 1,
        "salmon" => 5,
        "horse" | "donkey" | "mule" | "llama" | "trader_llama" | "skeleton_horse"
        | "zombie_horse" | "camel" | "camel_husk" => 6,
        "wolf" | "cod" | "pufferfish" | "tropical_fish" => 8,
        _ => 4,
    }
}

fn removed_from(name: &str, category: Category) -> Option<u32> {
    match name {
        "villager" | "wandering_trader" | "warden" | "iron_golem" | "snow_golem" | "shulker"
        | "copper_golem" | "wither" | "allay" => None,
        // Untamed cats and ocelots stay for two minutes.
        "cat" | "ocelot" => Some(2400),
        "camel_husk" | "zombie_horse" => Some(0),
        _ if category == Category::Creature => None,
        _ => Some(0),
    }
}
