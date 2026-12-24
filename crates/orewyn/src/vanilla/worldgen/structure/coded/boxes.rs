//! The box, column and dome writers of `StructurePiece`.

use super::{Ctx, Frame, Pos, Site, State, flag};
use crate::vanilla::worldgen::features::Heightmap;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// An inclusive box in local coordinates, `[x0, y0, z0]` to `[x1, y1, z1]`.
#[derive(Clone, Copy, Debug)]
pub struct BoxSpec(pub Pos, pub Pos);

impl BoxSpec {
    /// The positions, y outside, then x, then z, as vanilla walks them.
    fn positions(self) -> impl Iterator<Item = Pos> {
        let Self([x0, y0, z0], [x1, y1, z1]) = self;
        (y0..=y1).flat_map(move |y| (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| [x, y, z])))
    }

    /// Whether a position is on the surface of the box.
    fn on_edge(self, at: Pos) -> bool {
        (0..3).any(|a| at[a] == self.0[a] || at[a] == self.1[a])
    }
}

/// `StructurePiece.BlockSelector`: draws the block of each position of a box.
pub trait BlockSelector {
    /// The block at the local position `at`, `edge` on the surface of the box.
    fn next(&mut self, random: &mut WorldgenRandom, at: Pos, edge: bool) -> State;
}

impl Frame {
    /// `generateBox`: `edge` on the surface and `fill` inside; `skip_air` leaves air alone.
    pub fn fill_box(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        spec: BoxSpec,
        (edge, fill): (State, State),
        skip_air: bool,
    ) {
        for at in spec.positions() {
            if !skip_air || !self.is_air(ctx, site, at) {
                let state = if spec.on_edge(at) { edge } else { fill };
                self.place(ctx, site, state, at);
            }
        }
    }

    /// `generateBox` with a selector. It draws for every position, also outside the chunk.
    pub fn select_box(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        spec: BoxSpec,
        selector: &mut dyn BlockSelector,
        skip_air: bool,
    ) {
        for at in spec.positions() {
            if !skip_air || !self.is_air(ctx, site, at) {
                let state = selector.next(ctx.random, at, spec.on_edge(at));
                self.place(ctx, site, state, at);
            }
        }
    }

    /// `generateMaybeBox`: each position with a chance of `probability`; `inside` keeps only
    /// positions under the ocean floor.
    pub fn maybe_box(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        (probability, inside): (f32, bool),
        spec: BoxSpec,
        (edge, fill): (State, State),
        skip_air: bool,
    ) {
        for at in spec.positions() {
            if ctx.random.next_float() <= probability
                && (!skip_air || !self.is_air(ctx, site, at))
                && (!inside || self.is_interior(ctx, site, at))
            {
                let state = if spec.on_edge(at) { edge } else { fill };
                self.place(ctx, site, state, at);
            }
        }
    }

    /// `maybeGenerateBlock`.
    pub fn maybe_place(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        probability: f32,
        state: State,
        at: Pos,
    ) {
        if ctx.random.next_float() < probability {
            self.place(ctx, site, state, at);
        }
    }

    /// `generateAirBox`.
    pub fn air_box(&self, ctx: &mut Ctx<'_>, site: &Site, spec: BoxSpec) {
        let air = ctx
            .region
            .shared
            .registry
            .default_state("minecraft:air")
            .unwrap_or_default();
        for at in spec.positions() {
            self.place(ctx, site, air, at);
        }
    }

    /// `generateUpperHalfSphere`.
    pub fn dome(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        spec: BoxSpec,
        state: State,
        skip_air: bool,
    ) {
        let BoxSpec(min, max) = spec;
        let extent = [0, 1, 2].map(|a| java::i2f(max[a] - min[a] + 1));
        let centre = [0, 2].map(|a| java::i2f(min[a]) + extent[a] / 2.0);
        for at in spec.positions() {
            if skip_air && self.is_air(ctx, site, at) {
                continue;
            }
            let dx = (java::i2f(at[0]) - centre[0]) / (extent[0] * 0.5);
            let dy = java::i2f(at[1] - min[1]) / extent[1];
            let dz = (java::i2f(at[2]) - centre[1]) / (extent[2] * 0.5);
            if dx * dx + dy * dy + dz * dz <= 1.05 {
                self.place(ctx, site, state, at);
            }
        }
    }

    /// `isInterior`: whether the block above is in the chunk and under the ocean floor.
    #[must_use]
    pub fn is_interior(&self, ctx: &mut Ctx<'_>, site: &Site, [x, y, z]: Pos) -> bool {
        let at = self.world([x, y + 1, z]);
        site.chunk_box.contains(at)
            && at[1] < ctx.region.height(Heightmap::OceanFloorWg, at[0], at[2])
    }

    /// `fillColumnDown`: `state` downwards from `at` through air, liquids and water plants.
    pub fn fill_column_down(&self, ctx: &mut Ctx<'_>, site: &Site, state: State, at: Pos) {
        let [x, mut y, z] = self.world(at);
        if !site.chunk_box.contains([x, y, z]) {
            return;
        }
        while replaceable(ctx, [x, y, z]) && y > ctx.region.min_y() + 1 {
            ctx.region.set(x, y, z, state);
            y -= 1;
        }
    }
}

/// `isReplaceableByStructures`.
fn replaceable(ctx: &Ctx<'_>, [x, y, z]: Pos) -> bool {
    let registry = &ctx.region.shared.registry;
    let state = ctx.region.get(x, y, z);
    registry.has(state, flag::AIR)
        || matches!(
            registry.name(state),
            "minecraft:water"
                | "minecraft:lava"
                | "minecraft:glow_lichen"
                | "minecraft:seagrass"
                | "minecraft:tall_seagrass"
        )
}
