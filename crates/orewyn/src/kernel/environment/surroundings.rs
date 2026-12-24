//! The blocks around the body and the eyes of a player.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use crate::model::EquipmentSlot;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::combat::Surroundings;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width of a player.
pub(super) const WIDTH: f64 = 0.6;
/// What vanilla shrinks a box by before it looks for the blocks in it.
pub(super) const DEFLATE: f64 = 1.0e-3;
/// How far under the world the void starts to hurt.
const VOID_DEPTH: f64 = 64.0;
/// Vanilla's eye heights: standing, sneaking, swimming or gliding.
const EYES: [f64; 3] = [1.62, 1.27, 0.4];

const ARMOR: [EquipmentSlot; 4] = [
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(super) fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The cells that a box reaches into.
pub(super) fn cells(b: Aabb) -> impl Iterator<Item = Pos> {
    let [x0, y0, z0] = b.min.map(floor);
    let [x1, y1, z1] = b.max.map(floor);
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z])))
}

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
}

impl Cells<'_> {
    pub(crate) fn name(&self, pos: Pos) -> Option<(u32, &str)> {
        let state = self.chunks.state(pos)?;
        Some((state, self.registry.block_name(state)?))
    }

    pub(super) fn property(&self, state: u32, name: &str) -> Option<&str> {
        let properties = &self.registry.state(state)?.properties;
        let found = properties.iter().find(|(k, _)| &**k == name);
        found.map(|(_, v)| &**v)
    }

    /// How high a fluid stands in its block: full under more of itself.
    fn height(&self, [x, y, z]: Pos, state: u32) -> f64 {
        let above = self.name([x, y + 1, z]).map(|(_, name)| name);
        if above == self.registry.block_name(state) {
            return 1.0;
        }
        let level = self.property(state, "level").and_then(|l| l.parse().ok());
        // 0 is a source, 1 to 7 flow, 8 and up fall.
        let eighths: u8 = match level.unwrap_or(0_u8) {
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
        !physics.is_free(alone, Aabb { min, max })
    })
}

impl State {
    /// The blocks of the world of a player.
    pub(crate) fn cells_of(&self, player: EntityId) -> Option<Cells<'_>> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let registry = chunks.registry()?;
        Some(Cells { chunks, registry })
    }

    /// What the body of a player is in; the eyes and the armour are left out.
    pub(super) fn in_blocks(&self, player: EntityId) -> Option<Surroundings> {
        let p = self.parts.positions.get(&player)?;
        let cells_of = self.cells_of(player)?;
        let height = self.player_height(player);
        let body = Aabb::of_entity([p.x, p.y, p.z], WIDTH, height).shrunk(DEFLATE);
        let mut at = Surroundings {
            below_world: p.y < f64::from(cells_of.chunks.layers().0) - VOID_DEPTH,
            ..Surroundings::default()
        };
        for pos in cells(body) {
            let Some((state, name)) = cells_of.name(pos) else {
                continue;
            };
            match name {
                "minecraft:lava" => {
                    let top = f64::from(pos[1]) + cells_of.height(pos, state);
                    at.lava |= body.min[1] < top;
                }
                // Its lava stands at 15 pixels.
                "minecraft:lava_cauldron" => at.lava |= body.min[1] < f64::from(pos[1]) + 0.9375,
                "minecraft:fire" => at.fire = at.fire.or(Some(1.0)),
                "minecraft:soul_fire" => at.fire = Some(2.0),
                "minecraft:campfire" | "minecraft:soul_campfire" => {
                    if cells_of.property(state, "lit") == Some("true") {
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
                _ => at.water |= cells_of.wet(pos, body.min[1]),
            }
        }
        Some(at)
    }

    /// Whether a player's eyes are under water.
    pub(crate) fn eyes_in_water(&self, player: EntityId) -> bool {
        self.surroundings(player).is_some_and(|s| s.eyes_in_water)
    }

    /// Whether any of a player's body is in water.
    pub(crate) fn body_in_water(&self, player: EntityId) -> bool {
        self.in_blocks(player).is_some_and(|s| s.water)
    }

    /// Whether a player is in water or in rain: vanilla's `isInWaterOrRain`.
    pub(crate) fn in_water_or_rain(&self, player: EntityId) -> bool {
        self.surroundings(player).is_some_and(|s| s.water || s.rain)
    }

    /// What is around a player now; `None` without a position or a world of blocks.
    pub(super) fn surroundings(&self, player: EntityId) -> Option<Surroundings> {
        let mut at = self.in_blocks(player)?;
        let p = self.parts.positions.get(&player)?;
        let cells_of = self.cells_of(player)?;
        let stance = self
            .bodies
            .get(&player)
            .map(|b| b.stance)
            .unwrap_or_default();
        let pose = if stance.gliding || stance.swimming {
            2
        } else {
            usize::from(stance.sneaking)
        };
        let eye = p.y + EYES.get(pose).copied().unwrap_or(EYES[0]);
        let eye_cell = [floor(p.x), floor(eye), floor(p.z)];
        let bubbles = cells_of
            .name(eye_cell)
            .is_some_and(|(_, n)| n == "minecraft:bubble_column");
        at.eyes_in_water = !bubbles && cells_of.wet(eye_cell, eye);
        let half = WIDTH * 0.8 / 2.0;
        let eyes = Aabb {
            min: [p.x - half, eye - 5.0e-7, p.z - half],
            max: [p.x + half, eye + 5.0e-7, p.z + half],
        };
        at.suffocating = cells(eyes).any(|pos| cells_of.suffocates(pos, eyes));
        self.heat_underfoot(player, &mut at);
        let body = [p.y, p.y + self.player_height(player)];
        at.rain = body
            .iter()
            .any(|&y| cells_of.chunks.rains_at([floor(p.x), floor(y), floor(p.z)]));
        // Only the cold asks about the armour.
        at.warm = at.powder_snow
            && ARMOR.iter().any(|&slot| {
                let worn = self.item_in(player, slot);
                worn.is_some_and(|name| name.starts_with("minecraft:leather_"))
            });
        Some(at)
    }
}
