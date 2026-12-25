//! The spawn rules of `SpawnPlacements` and of the mobs.

use orewyn_shared::world::spawning::SpawnView;

use super::data::{AIR, Kind, LAVA, WATER};
use super::kinds::{Likes, Rule};
use super::light::magic_light;
use super::place::Place;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

impl Place<'_> {
    /// `SpawnPlacements.checkSpawnRules` for the natural cycle, or for a spawner.
    // complexity: 22, from before the limit (#1446)
    pub(super) fn allows(&self, kind: &Kind, random: &mut LegacyRandom) -> bool {
        let below = self.below();
        // `Mob.checkMobSpawnRules` asks nothing of the block below for a spawner.
        let ground = || self.spawner || below.block().on & kind.bit != 0;
        match kind.traits.rule {
            Rule::Any => true,
            Rule::Ground => ground(),
            Rule::Bright(tag) => below.tagged(tag) && self.bright_enough(),
            Rule::On(tag) => below.tagged(tag),
            Rule::PolarBear => {
                let tag = if self.in_biomes("polar_bears_spawn_on_alternate_blocks") {
                    "polar_bears_spawnable_on_alternate"
                } else {
                    "animals_spawnable_on"
                };
                below.tagged(tag) && self.bright_enough()
            }
            Rule::SkeletonHorse => below.tagged("animals_spawnable_on") && self.bright_enough(),
            Rule::Monster => self.dark_enough(random) && ground(),
            Rule::SurfaceMonster => {
                self.dark_enough(random) && ground() && (self.spawner || self.sees_sky())
            }
            Rule::ColdMonster => self.cold_monster(kind, random),
            Rule::Water(deep, shallow) => self.near_surface(deep, shallow),
            Rule::TropicalFish => {
                below.water()
                    && self.above().named("minecraft:water")
                    && (self.in_biomes("allows_tropical_fish_spawns_at_any_height")
                        || self.near_surface(13, 0))
            }
            Rule::Drowned => self.drowned(random),
            Rule::Guardian => {
                (random.next_int_bounded(20) == 0 || !self.sees_sky_from_water())
                    && (self.spawner || self.water())
                    && below.water()
            }
            Rule::GlowSquid => {
                self.pos[1] <= self.sea_level() - 33
                    && self.raw_light_at_noon() == 0
                    && self.named("minecraft:water")
            }
            Rule::Turtle => {
                self.pos[1] < self.sea_level() + 4 && below.tagged("sand") && self.bright_enough()
            }
            Rule::Ocelot => random.next_int_bounded(3) != 0,
            Rule::Bat => self.bat(kind, random),
            Rule::Ghast => random.next_int_bounded(20) == 0 && ground(),
            Rule::Slime => self.slime(kind, random),
            Rule::Strider => self.under_lava_surface(),
            Rule::NotOnWart => !below.named("minecraft:nether_wart_block"),
            // A spawner asks nothing of silverfish and endermites.
            Rule::AwayFromPlayers => self.spawner || (ground() && !self.player_within(5.0)),
            Rule::Patrol => self.light().1 <= 8 && ground(),
        }
    }

    fn bright_enough(&self) -> bool {
        self.raw_light_at_noon() > 8
    }

    /// `Mob.checkSpawnRules`: a mob refuses a place that it would walk away from.
    pub(super) fn liked(&self, kind: &Kind) -> bool {
        match kind.traits.likes {
            Likes::Anything => true,
            Likes::Dark => self.magic_light() <= 0.5,
            Likes::Grass => {
                self.below().named("minecraft:grass_block") || self.magic_light() >= 0.5
            }
            Likes::Jungle => {
                let below = self.below();
                self.pos[1] >= self.sea_level()
                    && (below.named("minecraft:grass_block")
                        || below.name().is_some_and(|n| n.ends_with("_leaves")))
            }
            // The blocks of vanilla's `InfestedBlock`, by the block that each hides in.
            Likes::HostBlock => {
                let host = |n: &str| {
                    matches!(
                        n.strip_prefix("minecraft:"),
                        Some(
                            "stone"
                                | "cobblestone"
                                | "stone_bricks"
                                | "mossy_stone_bricks"
                                | "cracked_stone_bricks"
                                | "chiseled_stone_bricks"
                                | "deepslate"
                        )
                    )
                };
                self.below().name().is_some_and(host) || self.magic_light() <= 0.5
            }
            Likes::Mycelium => {
                self.below().named("minecraft:mycelium") || self.magic_light() >= 0.5
            }
        }
    }

    /// Light as the eye of a mob weighs it, from 0 to 1.
    fn magic_light(&self) -> f32 {
        magic_light(self.raw_light(), self.dimension().ambient)
    }

    fn dark_enough(&self, random: &mut LegacyRandom) -> bool {
        let (sky, block) = self.light();
        if i32::from(sky) > random.next_int_bounded(32) {
            return false;
        }
        let dimension = self.dimension();
        if dimension.block_limit < 15 && block > dimension.block_limit {
            return false;
        }
        let limit = super::light::sample(dimension.light_test, random);
        u32::from(self.monster_light()) <= limit
    }

    fn cold_monster(&self, kind: &Kind, random: &mut LegacyRandom) -> bool {
        let ground = self.spawner || self.below().block().on & kind.bit != 0;
        let spawns = self.dark_enough(random) && ground;
        if self.spawner || self.in_biomes("spawns_cold_variants_underground") {
            return spawns;
        }
        let mut up = self.above();
        while up.named("minecraft:powder_snow") {
            up = up.above();
        }
        spawns && up.below().sees_sky()
    }

    fn near_surface(&self, deep: i32, shallow: i32) -> bool {
        let sea = self.sea_level();
        (sea - deep..=sea - shallow).contains(&self.pos[1])
            && self.below().water()
            && self.above().named("minecraft:water")
    }

    fn drowned(&self, random: &mut LegacyRandom) -> bool {
        // A spawner's drowned needs only the dark.
        if self.spawner {
            return self.dark_enough(random);
        }
        if !self.below().water() {
            return false;
        }
        let can = self.dark_enough(random) && self.water();
        if self.in_biomes("more_frequent_drowned_spawns") {
            random.next_int_bounded(15) == 0 && can
        } else {
            random.next_int_bounded(40) == 0 && self.pos[1] < self.sea_level() - 5 && can
        }
    }

    fn bat(&self, kind: &Kind, random: &mut LegacyRandom) -> bool {
        let [x, y, z] = self.pos;
        self.view().top(x, z).is_none_or(|top| y < top)
            && !random.next_boolean()
            && i32::from(self.raw_light()) <= random.next_int_bounded(4)
            && self.below().tagged("bats_spawnable_on")
            && self.below().block().on & kind.bit != 0
    }

    fn slime(&self, kind: &Kind, random: &mut LegacyRandom) -> bool {
        // A spawner's slime asks for no slime chunk and no swamp.
        if self.spawner {
            return true;
        }
        let ground = self.below().block().on & kind.bit != 0;
        let [x, y, z] = self.pos;
        if self.in_biomes("allows_surface_slime_spawns")
            && y > 50
            && y < 70
            && random.next_float() < self.slime_chance()
            && i32::from(self.raw_light()) <= random.next_int_bounded(8)
        {
            return ground;
        }
        let chunk = is_slime_chunk(x >> 4, z >> 4, self.seed());
        random.next_int_bounded(10) == 0 && chunk && y < 40 && ground
    }

    fn under_lava_surface(&self) -> bool {
        let mut up = self.above();
        while up.block().flags & LAVA != 0 {
            up = up.above();
        }
        up.block().flags & AIR != 0
    }

    pub(super) fn water(&self) -> bool {
        self.block().flags & WATER != 0
    }

    fn sees_sky(&self) -> bool {
        self.light().0 >= 15
    }

    /// Whether only water lies between the place and the open sky.
    fn sees_sky_from_water(&self) -> bool {
        let mut up = *self;
        while up.water() {
            up = up.above();
        }
        up.sees_sky()
    }

    pub(super) fn view(&self) -> &dyn SpawnView {
        self.view
    }
}

/// Whether slimes spawn below ground in the chunk: `WorldgenRandom.seedSlimeChunk`.
pub(super) fn is_slime_chunk(x: i32, z: i32, seed: i64) -> bool {
    let sum = seed
        .wrapping_add(i64::from(x.wrapping_mul(x).wrapping_mul(4_987_142)))
        .wrapping_add(i64::from(x.wrapping_mul(5_947_611)))
        .wrapping_add(i64::from(z.wrapping_mul(z)).wrapping_mul(4_392_871))
        .wrapping_add(i64::from(z.wrapping_mul(389_711)));
    LegacyRandom::new(sum ^ 0x3AD8_025F).next_int_bounded(10) == 0
}
