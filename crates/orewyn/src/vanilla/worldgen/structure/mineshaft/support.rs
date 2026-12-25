//! The wooden parts of a corridor: floors, frames, pillars, chains and cobwebs.

use super::piece::Piece;
use crate::vanilla::worldgen::features::Dir;
use crate::vanilla::worldgen::features::Region;
use crate::vanilla::worldgen::features::{State, flag};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::coded::Brush;
use crate::vanilla::worldgen::structure::geom::Pos;

/// How far a pillar goes down and a chain goes up.
const PILLAR: i32 = 20;
const CHAIN: i32 = 50;

impl Piece {
    /// `setPlanksBlock`: planks under the ocean floor where nothing sturdy is.
    pub(super) fn floor_plank_at(brush: &mut Brush<'_, '_, '_>, planks: State, at: Pos) {
        let (frame, site) = (brush.frame, brush.site);
        if !frame.is_interior(brush.ctx, site, at) {
            return;
        }
        let [x, y, z] = frame.world(at);
        if !brush.ctx.region.is_sturdy([x, y, z], Dir::Up) {
            brush.ctx.region.set(x, y, z, planks);
        }
    }

    /// [`Self::floor_plank_at`] with this piece's planks.
    pub(super) fn floor_plank(&self, brush: &mut Brush<'_, '_, '_>, at: Pos) {
        let planks = brush.state(self.planks(), &[]);
        Self::floor_plank_at(brush, planks, at);
    }

    /// `placeSupport`: a frame of fences and planks where there is a roof to hold.
    pub(super) fn support(&self, brush: &mut Brush<'_, '_, '_>, z: i32) {
        let (frame, site) = (brush.frame, brush.site);
        if (0..=2).any(|x| frame.is_air(brush.ctx, site, [x, 3, z])) {
            return;
        }
        let west = brush.state(self.fence(), &[("west", "true")]);
        let east = brush.state(self.fence(), &[("east", "true")]);
        let planks = brush.state(self.planks(), &[]);
        brush.fill(west, [0, 0, z], [0, 1, z]);
        brush.fill(east, [2, 0, z], [2, 1, z]);
        if brush.ctx.random.next_int_bounded(4) == 0 {
            brush.fill(planks, [0, 2, z], [0, 2, z]);
            brush.fill(planks, [2, 2, z], [2, 2, z]);
        } else {
            brush.fill(planks, [0, 2, z], [2, 2, z]);
            for (dz, facing) in [(-1, "south"), (1, "north")] {
                let torch = brush.state("minecraft:wall_torch", &[("facing", facing)]);
                frame.maybe_place(brush.ctx, site, 0.05, torch, [1, 2, z + dz]);
            }
        }
    }

    /// `placeDoubleLowerOrUpperSupport`: a log pillar down, or a chain up, from each side of
    /// the floor at `z` that got planks.
    pub(super) fn pillars(&self, brush: &mut Brush<'_, '_, '_>, z: i32) {
        for x in [0, 2] {
            let at = [x, -1, z];
            let planked = brush
                .frame
                .get(brush.ctx, brush.site, at)
                .is_some_and(|s| brush.ctx.region.shared.registry.name(s) == self.planks());
            if planked {
                self.pillar(brush, at);
            }
        }
    }

    /// `fillPillarDownOrChainUp`.
    // complexity: 26, from before the limit (#1446)
    fn pillar(&self, brush: &mut Brush<'_, '_, '_>, at: Pos) {
        let [x, y, z] = brush.frame.world(at);
        if !brush.site.chunk_box.contains([x, y, z]) {
            return;
        }
        let log = brush.state(self.log(), &[]);
        let fence = brush.state(self.fence(), &[]);
        let chain = brush.state("minecraft:iron_chain", &[]);
        let region = &mut *brush.ctx.region;
        let (mut down, mut up, mut far) = (true, true, 1);
        while down || up {
            if down {
                let below = y - far;
                let empty = replaceable(region, [x, below, z]) && !is_lava(region, [x, below, z]);
                if !empty && region.is_sturdy([x, below, z], Dir::Up) {
                    for fill in below + 1..y {
                        region.set(x, fill, z, log);
                    }
                    return;
                }
                down = far <= PILLAR && empty && below > region.min_y() + 1;
            }
            if up {
                let above = y + far;
                let empty = replaceable(region, [x, above, z]);
                if !empty && holds_chain(region, [x, above, z]) {
                    region.set(x, y + 1, z, fence);
                    for fill in y + 2..above {
                        region.set(x, fill, z, chain);
                    }
                    return;
                }
                up = far <= CHAIN && empty && above < region.max_y();
            }
            far += 1;
        }
    }
}

fn is_lava(region: &Region, [x, y, z]: Pos) -> bool {
    region.has(x, y, z, flag::LAVA)
}

/// `isReplaceableByStructures`.
fn replaceable(region: &Region, [x, y, z]: Pos) -> bool {
    let name = region.shared.registry.name(region.get(x, y, z));
    region.is_air(x, y, z)
        || matches!(
            name,
            "minecraft:water"
                | "minecraft:lava"
                | "minecraft:glow_lichen"
                | "minecraft:seagrass"
                | "minecraft:tall_seagrass"
        )
}

/// `canHangChainBelow`: a block whose underside holds a chain and that does not fall.
fn holds_chain(region: &Region, [x, y, z]: Pos) -> bool {
    let state = region.get(x, y, z);
    let at =
        java::count(Dir::ALL.iter().position(|d| *d == Dir::Down).unwrap_or(0)).cast_unsigned();
    region.has(x, y, z, 1 << (flag::CENTER_SHIFT + at))
        && !region.shared.registry.is_class(state, "FallingBlock")
}

/// `maybePlaceCobWeb`: inside the ground, by chance, where two neighbours hold it.
pub(super) fn cobweb(brush: &mut Brush<'_, '_, '_>, web: State, chance: f32, at: Pos) {
    let (frame, site) = (brush.frame, brush.site);
    if !frame.is_interior(brush.ctx, site, at) || brush.ctx.random.next_float() >= chance {
        return;
    }
    let pos = frame.world(at);
    let sturdy = Dir::ALL
        .iter()
        .filter(|d| {
            let n = d.from(pos);
            site.chunk_box.contains(n) && brush.ctx.region.is_sturdy(n, d.opposite())
        })
        .count();
    if sturdy >= 2 {
        brush.set(web, at);
    }
}
