//! `chorus_plant`: `ChorusFlowerBlock.generatePlant` and the connection states of
//! `ChorusPlantBlock`.

use super::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

/// `maxHorizontalSpread` of the feature.
const SPREAD: u32 = 8;

/// The default states that a plant is built from.
struct Plant {
    stem: State,
    flower: State,
    start: [i32; 3],
}

impl Plant {
    /// `ChorusPlantBlock.getStateWithConnections`.
    fn connected(&self, region: &Region, pos: [i32; 3]) -> State {
        let reg = &region.shared.registry;
        let mut state = self.stem;
        for dir in Dir::ALL {
            let [x, y, z] = dir.from(pos);
            let other = region.get(x, y, z);
            let joins = reg.block_index(other) == reg.block_index(self.stem)
                || reg.block_index(other) == reg.block_index(self.flower)
                || (dir == Dir::Down
                    && region
                        .shared
                        .blocks
                        .contains("supports_chorus_plant", reg.name(other)));
            state = reg.with(state, dir.name(), if joins { "true" } else { "false" });
        }
        state
    }

    /// Sets the stem at `pos` with the connections it has now.
    fn connect(&self, region: &mut Region, pos: [i32; 3]) {
        let state = self.connected(region, pos);
        region.set(pos[0], pos[1], pos[2], state);
    }

    /// `growTreeRecursive`.
    fn grow(&self, ctx: &mut Ctx, current: [i32; 3], depth: u32) {
        let [x, y, z] = current;
        let mut height = ctx.random.next_int_bounded(4) + 1;
        if depth == 0 {
            height += 1;
        }
        for i in 0..height {
            let target = [x, y + i + 1, z];
            if !neighbours_empty(ctx.region, target, None) {
                return;
            }
            self.connect(ctx.region, target);
            self.connect(ctx.region, Dir::Down.from(target));
        }
        let top = [x, y + height, z];
        let mut branched = false;
        if depth < 4 {
            let mut stems = ctx.random.next_int_bounded(4);
            if depth == 0 {
                stems += 1;
            }
            for _ in 0..stems {
                let dir = Dir::HORIZONTAL[java::index(ctx.random.next_int_bounded(4))];
                let target = dir.from(top);
                if target[0].abs_diff(self.start[0]) < SPREAD
                    && target[2].abs_diff(self.start[2]) < SPREAD
                    && ctx.region.is_air(target[0], target[1], target[2])
                    && ctx.region.is_air(target[0], target[1] - 1, target[2])
                    && neighbours_empty(ctx.region, target, Some(dir.opposite()))
                {
                    branched = true;
                    self.connect(ctx.region, target);
                    self.connect(ctx.region, dir.opposite().from(target));
                    self.grow(ctx, target, depth + 1);
                }
            }
        }
        if !branched {
            ctx.region.set(top[0], top[1], top[2], self.flower);
        }
    }
}

/// `allNeighborsEmpty`: whether the four sides, except `ignore`, are air.
fn neighbours_empty(region: &Region, pos: [i32; 3], ignore: Option<Dir>) -> bool {
    Dir::HORIZONTAL.iter().all(|&dir| {
        let [x, y, z] = dir.from(pos);
        Some(dir) == ignore || region.has(x, y, z, flag::AIR)
    })
}

/// `ChorusPlantFeature.place`.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let [x, y, z] = origin;
    let region = &*ctx.region;
    let reg = &region.shared.registry;
    let support = reg.name(region.get(x, y - 1, z));
    if !region.is_air(x, y, z)
        || !region
            .shared
            .blocks
            .contains("supports_chorus_plant", support)
    {
        return false;
    }
    let (Some(stem), Some(flower)) = (
        reg.default_state("minecraft:chorus_plant"),
        reg.default_state("minecraft:chorus_flower"),
    ) else {
        return false;
    };
    let plant = Plant {
        stem,
        flower: reg.with(flower, "age", "5"),
        start: origin,
    };
    plant.connect(ctx.region, origin);
    plant.grow(ctx, origin, 0);
    true
}
