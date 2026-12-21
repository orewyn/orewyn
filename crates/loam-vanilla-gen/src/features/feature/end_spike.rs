//! `end_spike`: the obsidian columns of the End, their cages, and what is under each crystal.

use serde_json::Value;

use super::Ctx;
use crate::data::DataError;
use crate::end::{EndSpike as Spike, spikes};
use crate::features::library::Library;
use crate::features::provider::bad;
use crate::features::region::Region;
use crate::features::registry::State;
use crate::random::RandomSource;

/// The lowest block Y of the End, where the columns start.
// ponytail: the vanilla End dimension type's `min_y`, because `Region` has the overworld's height.
// Upgrade path: read it from the region once the region carries its dimension's height.
const END_MIN_Y: i32 = 0;

/// Above this Y the square around a column is cleared.
const CLEAR_ABOVE: i32 = 65;

/// The config of `end_spike`, with the states it places.
pub struct EndSpike {
    /// The configured spikes; empty means the ten of the world seed.
    spikes: Vec<Spike>,
    obsidian: State,
    air: State,
    bars: State,
    bedrock: State,
    fire: State,
}

fn block(lib: &Library, name: &str) -> Result<State, DataError> {
    lib.shared
        .registry
        .default_state(name)
        .ok_or_else(|| bad(name))
}

fn parse_spike(v: &Value) -> Spike {
    let int = |key: &str| v[key].as_i64().unwrap_or(0) as i32;
    Spike {
        center_x: int("centerX"),
        center_z: int("centerZ"),
        radius: int("radius"),
        height: int("height"),
        guarded: v["guarded"].as_bool().unwrap_or(false),
    }
}

impl EndSpike {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            spikes: v["spikes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(parse_spike)
                .collect(),
            obsidian: block(lib, "minecraft:obsidian")?,
            air: block(lib, "minecraft:air")?,
            bars: block(lib, "minecraft:iron_bars")?,
            bedrock: block(lib, "minecraft:bedrock")?,
            fire: block(lib, "minecraft:fire")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let seeded;
        let list = if self.spikes.is_empty() {
            seeded = spikes(ctx.region.seed);
            &seeded[..]
        } else {
            &self.spikes
        };
        for spike in list {
            if spike.is_center_within_chunk(origin[0], origin[2]) {
                self.place_spike(ctx, spike);
            }
        }
        true
    }

    fn place_spike(&self, ctx: &mut Ctx, spike: &Spike) {
        self.column(ctx.region, spike);
        if spike.guarded {
            self.cage(ctx.region, spike);
        }
        // ponytail: the end crystal is an entity and is not spawned; its yaw is still drawn, so
        // the random stream matches. Upgrade path: the dragon fight (0.3.6) spawns it at
        // `(center_x + 0.5, height + 1, center_z + 0.5)`.
        ctx.random.next_float();
        let (x, y, z) = (spike.center_x, spike.height, spike.center_z);
        ctx.region.set(x, y, z, self.bedrock);
        // `FireBlock.getState` on bedrock is the default fire.
        ctx.region.set(x, y + 1, z, self.fire);
    }

    fn column(&self, region: &mut Region, spike: &Spike) {
        let r = spike.radius;
        for dz in -r..=r {
            for y in END_MIN_Y..=spike.height + 10 {
                for dx in -r..=r {
                    let (x, z) = (spike.center_x + dx, spike.center_z + dz);
                    if dx * dx + dz * dz <= r * r + 1 && y < spike.height {
                        region.set(x, y, z, self.obsidian);
                    } else if y > CLEAR_ABOVE {
                        region.set(x, y, z, self.air);
                    }
                }
            }
        }
    }

    /// The walls and roof of iron bars, five blocks wide and four high.
    fn cage(&self, region: &mut Region, spike: &Spike) {
        for dx in -2_i32..=2 {
            for dz in -2_i32..=2 {
                for dy in 0..=3 {
                    let (wall_x, wall_z, roof) = (dx.abs() == 2, dz.abs() == 2, dy == 3);
                    if !(wall_x || wall_z || roof) {
                        continue;
                    }
                    let along_z = wall_x || roof;
                    let along_x = wall_z || roof;
                    let sides = [
                        ("north", along_z && dz != -2),
                        ("south", along_z && dz != 2),
                        ("west", along_x && dx != -2),
                        ("east", along_x && dx != 2),
                    ];
                    let reg = &region.shared.registry;
                    let state = sides.iter().fold(self.bars, |s, &(side, on)| {
                        reg.with(s, side, if on { "true" } else { "false" })
                    });
                    let (x, z) = (spike.center_x + dx, spike.center_z + dz);
                    region.set(x, spike.height + dy, z, state);
                }
            }
        }
    }
}
