//! The block writers of `OceanMonumentPiece`, in the local coordinates of one piece.

use super::grid::{DOWN, Node};
use crate::vanilla::worldgen::features::State;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::random::WorldgenRandom;
use crate::vanilla::worldgen::structure::coded::{BoxSpec, Frame};
use crate::vanilla::worldgen::structure::geom::Pos;
use crate::vanilla::worldgen::structure::piece::Site;

/// The sea level of the overworld, the only dimension with monuments.
const SEA_LEVEL: i32 = 63;

/// The blocks of a monument.
#[derive(Clone, Copy)]
pub(super) struct Mat(usize);

pub(super) const GRAY: Mat = Mat(0);
pub(super) const LIGHT: Mat = Mat(1);
pub(super) const BLACK: Mat = Mat(2);
pub(super) const LAMP: Mat = Mat(3);
pub(super) const GOLD: Mat = Mat(4);
pub(super) const SPONGE: Mat = Mat(5);
const WATER: Mat = Mat(6);
const AIR: Mat = Mat(7);

const NAMES: [&str; 8] = [
    "minecraft:prismarine",
    "minecraft:prismarine_bricks",
    "minecraft:dark_prismarine",
    "minecraft:sea_lantern",
    "minecraft:gold_block",
    "minecraft:wet_sponge",
    "minecraft:water",
    "minecraft:air",
];

/// What a water box leaves alone (`FILL_KEEP`).
const KEPT: [&str; 4] = [
    "minecraft:ice",
    "minecraft:packed_ice",
    "minecraft:blue_ice",
    "minecraft:water",
];

/// One box of a table: its block and `[x0, y0, z0, x1, y1, z1]`.
pub(super) type Op = (Mat, [i32; 6]);

/// Writes the blocks of one piece into the chunk being decorated.
pub(super) struct Painter<'a, 'c> {
    frame: &'a Frame,
    ctx: &'a mut Ctx<'c>,
    site: &'a Site,
    states: [State; 8],
}

impl<'a, 'c> Painter<'a, 'c> {
    pub(super) fn new(frame: &'a Frame, ctx: &'a mut Ctx<'c>, site: &'a Site) -> Self {
        let registry = &ctx.region.shared.registry;
        let states = NAMES.map(|n| registry.default_state(n).unwrap_or_default());
        Self {
            frame,
            ctx,
            site,
            states,
        }
    }

    /// The decoration random source.
    pub(super) fn random(&mut self) -> &mut WorldgenRandom {
        self.ctx.random
    }

    /// `generateBox` with one block.
    pub(super) fn fill(&mut self, mat: Mat, from: Pos, to: Pos) {
        let state = self.states[mat.0];
        let spec = BoxSpec(from, to);
        self.frame
            .fill_box(self.ctx, self.site, spec, (state, state), false);
    }

    /// `placeBlock`.
    pub(super) fn put(&mut self, mat: Mat, at: Pos) {
        let state = self.states[mat.0];
        self.frame.place(self.ctx, self.site, state, at);
    }

    /// The boxes of a table, in order.
    pub(super) fn boxes(&mut self, table: &[Op]) {
        for &(mat, [x0, y0, z0, x1, y1, z1]) in table {
            self.fill(mat, [x0, y0, z0], [x1, y1, z1]);
        }
    }

    /// Calls `each` for every position of a box, y outside, then x, then z.
    fn walk(&mut self, [x0, y0, z0]: Pos, [x1, y1, z1]: Pos, mut each: impl FnMut(&mut Self, Pos)) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    each(self, [x, y, z]);
                }
            }
        }
    }

    /// `generateWaterBox`: water below the sea level and air above, around ice and water.
    pub(super) fn water(&mut self, from: Pos, to: Pos) {
        self.walk(from, to, |p, at| {
            let found = p.frame.get(p.ctx, p.site, at);
            let registry = &p.ctx.region.shared.registry;
            if found.is_some_and(|s| KEPT.contains(&registry.name(s))) {
                return;
            }
            let high = p.frame.world(at)[1] >= SEA_LEVEL;
            p.put(if high { AIR } else { WATER }, at);
        });
    }

    /// `generateBoxOnFillOnly`: `mat` where there is still water.
    pub(super) fn on_water(&mut self, mat: Mat, from: Pos, to: Pos) {
        self.walk(from, to, |p, at| {
            if p.frame.get(p.ctx, p.site, at) == Some(p.states[WATER.0]) {
                p.put(mat, at);
            }
        });
    }

    /// `generateDefaultFloor`: the floor of one cell, with a hole where it opens downwards.
    pub(super) fn floor(&mut self, (x, z): (i32, i32), cell: Node<'_>) {
        let slab = |mat, [x0, z0]: [i32; 2], [x1, z1]: [i32; 2]| {
            (mat, [x + x0, 0, z + z0, x + x1, 0, z + z1])
        };
        if !cell.open(DOWN) {
            return self.boxes(&[slab(GRAY, [0, 0], [7, 7])]);
        }
        self.boxes(&[
            slab(GRAY, [0, 0], [2, 7]),
            slab(GRAY, [5, 0], [7, 7]),
            slab(GRAY, [3, 0], [4, 2]),
            slab(GRAY, [3, 5], [4, 7]),
            slab(LIGHT, [3, 2], [4, 2]),
            slab(LIGHT, [3, 5], [4, 5]),
            slab(LIGHT, [2, 3], [2, 4]),
            slab(LIGHT, [5, 3], [5, 4]),
        ]);
    }

    /// Water boxes where the cell is open in a direction.
    pub(super) fn doors(&mut self, cell: Node<'_>, doors: &[(usize, Pos, Pos)]) {
        for &(d, from, to) in doors {
            if cell.open(d) {
                self.water(from, to);
            }
        }
    }

    /// `chunkIntersects`: whether the columns of a local rectangle meet the chunk.
    pub(super) fn meets(&self, (x0, z0): (i32, i32), (x1, z1): (i32, i32)) -> bool {
        let (a, b) = (self.frame.world([x0, 0, z0]), self.frame.world([x1, 0, z1]));
        let chunk = &self.site.chunk_box;
        chunk.max[0] >= a[0].min(b[0])
            && chunk.min[0] <= a[0].max(b[0])
            && chunk.max[2] >= a[2].min(b[2])
            && chunk.min[2] <= a[2].max(b[2])
    }

    /// The four pillars' blocks under the floor (`fillColumnDown`).
    pub(super) fn column_down(&mut self, mat: Mat, at: Pos) {
        let state = self.states[mat.0];
        self.frame.fill_column_down(self.ctx, self.site, state, at);
    }
}
