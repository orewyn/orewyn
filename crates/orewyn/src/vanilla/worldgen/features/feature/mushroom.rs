//! `huge_brown_mushroom` and `huge_red_mushroom`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of a huge mushroom.
pub struct Mushroom {
    red: bool,
    cap: StateProvider,
    stem: StateProvider,
    radius: i32,
    can_place_on: BlockPredicate,
}

impl Mushroom {
    pub(super) fn parse(lib: &Library, ty: &str, v: &Value) -> Result<Self, DataError> {
        let red = ty == "huge_red_mushroom";
        Ok(Self {
            red,
            cap: StateProvider::parse(lib, &v["cap_provider"])?,
            stem: StateProvider::parse(lib, &v["stem_provider"])?,
            radius: v["foliage_radius"]
                .as_i64()
                .map(java::l2i)
                .or_else(|| red.then_some(2))
                .ok_or_else(|| bad("foliage_radius"))?,
            can_place_on: BlockPredicate::parse(&lib.shared.registry, &v["can_place_on"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let mut height = ctx.random.next_int_bounded(3) + 4;
        if ctx.random.next_int_bounded(12) == 0 {
            height *= 2;
        }
        if !self.fits(ctx, origin, height) {
            return false;
        }
        if self.red {
            self.red_cap(ctx, origin, height);
        } else {
            self.brown_cap(ctx, origin, height);
        }
        for dy in 0..height {
            let state = self.stem.get(ctx.region, ctx.random, origin);
            grow(ctx, [origin[0], origin[1] + dy, origin[2]], state);
        }
        true
    }

    /// `isValidPosition`.
    fn fits(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32) -> bool {
        let [x, y, z] = origin;
        if y < ctx.region.min_y() + 1
            || y + height + 1 > ctx.region.max_y()
            || !self.can_place_on.test(ctx.region, Dir::Down.from(origin))
        {
            return false;
        }
        for dy in 0..=height {
            // Vanilla passes a height of -1 here, so a red mushroom only checks its column.
            let radius = if self.red || dy <= 3 { 0 } else { self.radius };
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    let state = ctx.region.get(x + dx, y + dy, z + dz);
                    let shared = &ctx.region.shared;
                    if !shared.registry.has(state, flag::AIR)
                        && !shared
                            .blocks
                            .contains("minecraft:leaves", shared.registry.name(state))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn red_cap(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32) {
        let center = self.radius - 2;
        for dy in height - 3..=height {
            let r = if dy < height {
                self.radius
            } else {
                self.radius - 1
            };
            for dx in -r..=r {
                for dz in -r..=r {
                    if dy < height && (dx.abs() == r) == (dz.abs() == r) {
                        continue;
                    }
                    let state = self.cap.get(ctx.region, ctx.random, origin);
                    let faces = [
                        ("up", dy >= height - 1),
                        ("west", dx < -center),
                        ("east", dx > center),
                        ("north", dz < -center),
                        ("south", dz > center),
                    ];
                    let state = with_faces(ctx, state, &faces);
                    grow(ctx, [origin[0] + dx, origin[1] + dy, origin[2] + dz], state);
                }
            }
        }
    }

    fn brown_cap(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32) {
        let r = self.radius;
        for dx in -r..=r {
            for dz in -r..=r {
                let (x_edge, z_edge) = (dx.abs() == r, dz.abs() == r);
                if x_edge && z_edge {
                    continue;
                }
                let state = self.cap.get(ctx.region, ctx.random, origin);
                let faces = [
                    ("west", dx == -r || z_edge && dx == 1 - r),
                    ("east", dx == r || z_edge && dx == r - 1),
                    ("north", dz == -r || x_edge && dz == 1 - r),
                    ("south", dz == r || x_edge && dz == r - 1),
                ];
                let state = with_faces(ctx, state, &faces);
                grow(
                    ctx,
                    [origin[0] + dx, origin[1] + height, origin[2] + dz],
                    state,
                );
            }
        }
    }
}

fn with_faces(ctx: &Ctx, state: State, faces: &[(&str, bool)]) -> State {
    faces.iter().fold(state, |s, &(face, on)| {
        let value = if on { "true" } else { "false" };
        ctx.region.shared.registry.with(s, face, value)
    })
}

/// `placeMushroomBlock`: only into air or a block that mushrooms replace.
fn grow(ctx: &mut Ctx, [x, y, z]: [i32; 3], state: State) {
    let here = ctx.region.get(x, y, z);
    let shared = &ctx.region.shared;
    if shared.registry.has(here, flag::AIR)
        || shared.blocks.contains(
            "minecraft:replaceable_by_mushrooms",
            shared.registry.name(here),
        )
    {
        ctx.region.set(x, y, z, state);
    }
}
