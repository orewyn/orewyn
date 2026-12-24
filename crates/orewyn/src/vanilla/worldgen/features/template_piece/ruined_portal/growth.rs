//! What `RuinedPortalPiece.postProcess` grows around the placed template.

use crate::vanilla::worldgen::math::java;
use serde_json::json;

use super::Properties;
use crate::vanilla::worldgen::features::Heightmap;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::flag;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::{BBox, Pos};

/// The chance of netherrack by the distance from the centre.
const SPREAD: [f32; 14] = [
    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 0.4, 0.2,
];

/// `Direction.Plane.HORIZONTAL`: the step, the face of a block on that side and the face of
/// a vine that hangs from it.
const SIDES: [([i32; 2], usize, &str); 4] = [
    ([0, -1], 2, "south"),
    ([1, 0], 5, "west"),
    ([0, 1], 3, "north"),
    ([-1, 0], 4, "east"),
];

pub(super) struct Growth<'a, 'c> {
    ctx: &'a mut Ctx<'c>,
    bbox: BBox,
    placement: &'static str,
    properties: Properties,
    protected: Option<BlockSet>,
}

impl<'a, 'c> Growth<'a, 'c> {
    pub(super) fn new(
        ctx: &'a mut Ctx<'c>,
        bbox: BBox,
        placement: &'static str,
        properties: Properties,
    ) -> Self {
        let protected = BlockSet::parse(&json!("#minecraft:features_cannot_replace")).ok();
        Self {
            ctx,
            bbox,
            placement,
            properties,
            protected,
        }
    }

    /// `spreadNetherrack`, the drip columns under the portal, then vines and leaves.
    pub(super) fn run(mut self) {
        self.spread();
        self.drip_below();
        if !(self.properties.vines || self.properties.overgrown) {
            return;
        }
        let BBox { min, max } = self.bbox;
        for z in min[2]..=max[2] {
            for y in min[1]..=max[1] {
                for x in min[0]..=max[0] {
                    if self.properties.vines {
                        self.vine([x, y, z]);
                    }
                    if self.properties.overgrown {
                        self.leaves([x, y, z]);
                    }
                }
            }
        }
    }

    fn name_at(&self, [x, y, z]: Pos) -> &str {
        let state = self.ctx.region.get(x, y, z);
        self.ctx.region.shared.registry.name(state)
    }

    fn is_air(&self, [x, y, z]: Pos) -> bool {
        self.ctx.region.has(x, y, z, flag::AIR)
    }

    fn set(&mut self, [x, y, z]: Pos, block: &str) {
        let state = self.ctx.region.shared.registry.parse(block);
        self.ctx.region.set(x, y, z, state.unwrap_or_default());
    }

    /// `maybeAddVines`.
    fn vine(&mut self, at: Pos) {
        if self.is_air(at) || self.name_at(at) == "minecraft:vine" {
            return;
        }
        let ([dx, dz], face, hangs) = SIDES[java::index(self.ctx.random.next_int_bounded(4)) % 4];
        let beside = [at[0] + dx, at[1], at[2] + dz];
        let full =
            flag::FULL_COLLISION | 1 << (flag::STURDY_SHIFT + java::count(face).cast_unsigned());
        if self.is_air(beside) && self.ctx.region.has(at[0], at[1], at[2], full) {
            self.set(beside, &format!("minecraft:vine[{hangs}=true]"));
        }
    }

    /// `maybeAddLeavesAbove`.
    fn leaves(&mut self, at: Pos) {
        let above = [at[0], at[1] + 1, at[2]];
        if self.ctx.random.next_float() < 0.5
            && self.name_at(at) == "minecraft:netherrack"
            && self.is_air(above)
        {
            self.set(above, "minecraft:jungle_leaves[persistent=true]");
        }
    }

    fn replaceable(&self, [x, y, z]: Pos) -> bool {
        let state = self.ctx.region.get(x, y, z);
        let shared = &self.ctx.region.shared;
        let name = shared.registry.name(state);
        name != "minecraft:air"
            && name != "minecraft:obsidian"
            && !self
                .protected
                .as_ref()
                .is_some_and(|set| set.contains(shared, state))
            && (self.placement == "in_nether" || name != "minecraft:lava")
    }

    /// `placeNetherrackOrMagma`.
    fn netherrack(&mut self, at: Pos) {
        if !self.replaceable(at) {
            return;
        }
        let magma = !self.properties.cold && self.ctx.random.next_float() < 0.07;
        let block = if magma {
            "minecraft:magma_block"
        } else {
            "minecraft:netherrack"
        };
        self.set(at, block);
    }

    /// `addNetherrackDripColumn`.
    fn drip(&mut self, mut at: Pos) {
        self.netherrack(at);
        let mut left = 8;
        while left > 0 && self.ctx.random.next_float() < 0.5 {
            at[1] -= 1;
            left -= 1;
            self.netherrack(at);
        }
    }

    fn drip_below(&mut self) {
        let BBox { min, max } = self.bbox;
        for x in min[0] + 1..max[0] {
            for z in min[2] + 1..max[2] {
                if self.name_at([x, min[1], z]) == "minecraft:netherrack" {
                    self.drip([x, min[1] - 1, z]);
                }
            }
        }
    }

    /// `spreadNetherrack`.
    fn spread(&mut self) {
        let BBox { min, max } = self.bbox;
        let follow = matches!(self.placement, "on_land_surface" | "on_ocean_floor");
        let map = if self.placement == "on_ocean_floor" {
            Heightmap::OceanFloorWg
        } else {
            Heightmap::WorldSurfaceWg
        };
        let [cx, cz] = [0, 2].map(|a| min[a] + (max[a] - min[a] + 1) / 2);
        let width = (max[0] - min[0] + 1 + max[2] - min[2] + 1) / 2;
        let adjustment = self.ctx.random.next_int_bounded((8 - width / 2).max(1));
        let reach = java::count(SPREAD.len());
        for x in cx - reach..=cx + reach {
            for z in cz - reach..=cz + reach {
                let distance = (x - cx).abs() + (z - cz).abs();
                let Some(&chance) = SPREAD.get(java::index((distance + adjustment).max(0))) else {
                    continue;
                };
                if self.ctx.random.next_double() >= f64::from(chance) {
                    continue;
                }
                let surface = self.ctx.region.height(map, x, z) - 1;
                let y = if follow { surface } else { min[1].min(surface) };
                if (y - min[1]).abs() <= 3 && self.replaceable([x, y, z]) {
                    self.netherrack([x, y, z]);
                    if self.properties.overgrown {
                        self.leaves([x, y, z]);
                    }
                    self.drip([x, y - 1, z]);
                }
            }
        }
    }
}
