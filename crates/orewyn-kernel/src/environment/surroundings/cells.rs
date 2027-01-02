//! The blocks of one world, read for a body with its feet at a point: of a player or a mob.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use crate::kernel::chunks::{Near, WorldChunks};
use crate::kernel::combat::Surroundings;

use super::{DEFLATE, VOID_DEPTH, cells, floor};

/// One block and nothing else, to ask the physics about its shape.
struct Alone(Pos, u32);

impl BlockReader for Alone {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        ([x, y, z] == self.0).then_some(self.1)
    }
}

/// The blocks of one world, as the surroundings are read from them.
pub(crate) struct Cells<'a> {
    pub chunks: &'a WorldChunks,
    pub registry: &'a BlockRegistry,
    near: Near<'a>,
}

impl<'a> Cells<'a> {
    pub(crate) fn new(chunks: &'a WorldChunks, registry: &'a BlockRegistry) -> Self {
        let near = chunks.near();
        Self {
            chunks,
            registry,
            near,
        }
    }

    pub(crate) fn name(&self, pos: Pos) -> Option<(u32, &str)> {
        let state = self.near.state(pos)?;
        Some((state, self.registry.block_name(state)?))
    }

    pub(in crate::environment) fn property(&self, state: u32, name: &str) -> Option<&str> {
        let properties = &self.registry.state(state)?.properties;
        let found = properties.iter().find(|(k, _)| &**k == name);
        found.map(|(_, v)| &**v)
    }

    /// The `level` of a state, of a fluid or of a cauldron.
    pub(in crate::environment) fn level(&self, state: u32) -> Option<u8> {
        self.property(state, "level").and_then(|l| l.parse().ok())
    }

    /// How high a fluid stands in its block: full under more of itself.
    fn height(&self, [x, y, z]: Pos, state: u32) -> f64 {
        let above = self.name([x, y + 1, z]).map(|(_, name)| name);
        if above == self.registry.block_name(state) {
            return 1.0;
        }
        // 0 is a source, 1 to 7 flow, 8 and up fall.
        let eighths: u8 = match self.level(state).unwrap_or(0) {
            flowing @ 1..=7 => 8 - flowing,
            _ => 8,
        };
        f64::from(eighths) / 9.0
    }

    /// The water at a cell: whether a box reaches under its surface.
    fn wet(&self, pos: Pos, bottom: f64) -> bool {
        let Some((state, name)) = self.name(pos) else {
            return false;
        };
        let physics = self.chunks.providers.physics.as_deref();
        let water = name == "minecraft:water" || physics.is_some_and(|p| p.is_water(state));
        let height = if name == "minecraft:water" {
            self.height(pos, state)
        } else {
            1.0
        };
        water && bottom < f64::from(pos[1]) + height
    }

    /// The powder snow that a body of this size at `feet` is in.
    pub(crate) fn powder_snow(&self, feet: [f64; 3], width: f64, height: f64) -> Vec<Pos> {
        let body = Aabb::of_entity(feet.into(), width, height).shrunk(DEFLATE);
        cells(body)
            .filter(|&pos| {
                let name = self.name(pos);
                name.is_some_and(|(_, name)| name == "minecraft:powder_snow")
            })
            .collect()
    }

    /// What a body with its feet at a point is in; the eyes and what lies over it are
    /// left out.
    pub(crate) fn around(&self, feet: [f64; 3], width: f64, height: f64) -> Surroundings {
        let body = Aabb::of_entity(feet.into(), width, height).shrunk(DEFLATE);
        let mut at = Surroundings {
            below_world: feet[1] < f64::from(self.chunks.layers().0) - VOID_DEPTH,
            ..Surroundings::default()
        };
        for pos in cells(body) {
            let Some((state, name)) = self.name(pos) else {
                continue;
            };
            match name {
                "minecraft:lava" => {
                    let top = f64::from(pos[1]) + self.height(pos, state);
                    at.lava |= body.min.y < top;
                }
                // Its lava stands at 15 pixels.
                "minecraft:lava_cauldron" => at.lava |= body.min.y < f64::from(pos[1]) + 0.9375,
                "minecraft:fire" => at.fire = at.fire.or(Some(1.0)),
                "minecraft:soul_fire" => at.fire = Some(2.0),
                "minecraft:campfire" | "minecraft:soul_campfire" => {
                    if self.property(state, "lit") == Some("true") {
                        let soul = if name == "minecraft:campfire" {
                            1.0
                        } else {
                            2.0
                        };
                        at.campfire = Some(at.campfire.unwrap_or(soul).max(soul));
                    }
                }
                "minecraft:cactus" => at.cactus = true,
                "minecraft:powder_snow" => at.powder_snow = true,
                "minecraft:wither_rose" => at.wither_rose = true,
                "minecraft:water_cauldron" | "minecraft:powder_snow_cauldron" => {
                    // The content stands at 6 pixels, and 3 more for each level.
                    let pixels = 6 + 3 * self.level(state).unwrap_or(1);
                    if body.min.y < f64::from(pos[1]) + f64::from(pixels) / 16.0 {
                        at.cauldron = Some(pos);
                    }
                }
                _ => at.water |= self.wet(pos, body.min.y),
            }
        }
        at
    }

    /// Adds what is at the eyes and over the body: water, a block that suffocates, rain.
    pub(crate) fn above(&self, at: &mut Surroundings, feet: [f64; 3], size: [f64; 3]) {
        let ([x, y, z], [width, height, eye]) = (feet, size);
        let eye_cell = [floor(x), floor(eye), floor(z)];
        let bubbles = self
            .name(eye_cell)
            .is_some_and(|(_, n)| n == "minecraft:bubble_column");
        at.eyes_in_water = !bubbles && self.wet(eye_cell, eye);
        let half = width * 0.8 / 2.0;
        let eyes = Aabb {
            min: [x - half, eye - 5.0e-7, z - half].into(),
            max: [x + half, eye + 5.0e-7, z + half].into(),
        };
        at.suffocating = cells(eyes).any(|pos| self.suffocates(pos, eyes));
        let body = [y, y + height];
        at.rain = body
            .iter()
            .any(|&y| self.chunks.rains_at([floor(x), floor(y), floor(z)]));
    }

    /// Whether the block that a body stands on is magma.
    pub(crate) fn magma_under(&self, [x, y, z]: [f64; 3]) -> bool {
        let below = self.name([x, y - 0.2, z].map(floor));
        below.is_some_and(|(_, name)| name == "minecraft:magma_block")
    }

    /// Whether the eyes are in a block that suffocates: a full cube, or soul sand and mud.
    fn suffocates(&self, pos: Pos, eyes: Aabb) -> bool {
        let Some(physics) = self.chunks.providers.physics.as_deref() else {
            return false;
        };
        let Some((state, name)) = self.name(pos) else {
            return false;
        };
        if self.registry.is_air(state) {
            return false;
        }
        let name = name.trim_start_matches("minecraft:");
        let air_holes = name.ends_with("glass")
            || name.ends_with("_leaves")
            || name.ends_with("copper_grate")
            || matches!(name, "mangrove_roots" | "moving_piston");
        let always = matches!(name, "soul_sand" | "mud" | "farmland" | "dirt_path");
        let alone = Alone(pos, state);
        !air_holes && !physics.is_free(&alone, eyes) && (always || full_cube(physics, &alone))
    }
}

/// Whether the shape of the block fills the eight corners and the middle of its cell, which
/// hollow blocks such as cauldrons do not.
fn full_cube(physics: &dyn Physics, alone: &Alone) -> bool {
    let at = alone.0.map(f64::from);
    (0..9_u8).all(|probe| {
        let min: [f64; 3] = std::array::from_fn(|axis| {
            let offset = match probe {
                8 => 0.5,
                corner if corner >> axis & 1 == 1 => 0.998,
                _ => 0.001,
            };
            at.get(axis).copied().unwrap_or_default() + offset
        });
        let max = min.map(|v| v + 0.001);
        !physics.is_free(
            alone,
            Aabb {
                min: min.into(),
                max: max.into(),
            },
        )
    })
}
