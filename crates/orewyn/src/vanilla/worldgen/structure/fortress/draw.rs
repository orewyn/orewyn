//! The block writers of one piece in one chunk, in the local coordinates of its frame.

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::State;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::structure::coded::{BoxSpec, Frame};
use crate::vanilla::worldgen::structure::geom::Pos;
use crate::vanilla::worldgen::structure::piece::Site;

/// The states that fortresses are built of.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) bricks: State,
    pub(super) air: State,
    pub(super) fence: State,
    /// Fences joined west and east.
    pub(super) we: State,
    /// Fences joined north and south.
    pub(super) ns: State,
    /// `ns` joined west too.
    pub(super) nsw: State,
    /// `ns` joined east too.
    pub(super) nse: State,
    pub(super) stairs: State,
    pub(super) soul_sand: State,
    pub(super) wart: State,
    pub(super) lava: State,
    pub(super) spawner: State,
}

impl Palette {
    fn new(ctx: &Ctx<'_>) -> Result<Self, DataError> {
        let registry = &ctx.region.shared.registry;
        let state = |name: &str| {
            registry
                .default_state(name)
                .ok_or_else(|| DataError::invalid(format!("no block {name}")))
        };
        let fence = state("minecraft:nether_brick_fence")?;
        let joined = |sides: &[&str]| {
            sides
                .iter()
                .fold(fence, |s, side| registry.with(s, side, "true"))
        };
        Ok(Self {
            bricks: state("minecraft:nether_bricks")?,
            air: state("minecraft:air")?,
            fence,
            we: joined(&["west", "east"]),
            ns: joined(&["north", "south"]),
            nsw: joined(&["north", "south", "west"]),
            nse: joined(&["north", "south", "east"]),
            stairs: state("minecraft:nether_brick_stairs")?,
            soul_sand: state("minecraft:soul_sand")?,
            wart: state("minecraft:nether_wart")?,
            lava: state("minecraft:lava")?,
            spawner: state("minecraft:spawner")?,
        })
    }

    /// The fence joined to `sides`.
    pub(super) fn joined(&self, ctx: &Ctx<'_>, sides: [&str; 2]) -> State {
        let registry = &ctx.region.shared.registry;
        sides
            .iter()
            .fold(self.fence, |s, side| registry.with(s, side, "true"))
    }
}

pub(super) struct Draw<'a, 'c> {
    pub(super) frame: &'a Frame,
    pub(super) ctx: &'a mut Ctx<'c>,
    pub(super) site: &'a Site,
    pub(super) p: Palette,
}

impl<'a, 'c> Draw<'a, 'c> {
    pub(super) fn new(
        frame: &'a Frame,
        ctx: &'a mut Ctx<'c>,
        site: &'a Site,
    ) -> Result<Self, DataError> {
        let p = Palette::new(ctx)?;
        Ok(Self {
            frame,
            ctx,
            site,
            p,
        })
    }

    /// `generateBox` with one state for the edge and the inside, from `min` to `max`.
    pub(super) fn boxed(&mut self, [x0, y0, z0, x1, y1, z1]: [i32; 6], state: State) {
        let spec = BoxSpec([x0, y0, z0], [x1, y1, z1]);
        self.frame
            .fill_box(self.ctx, self.site, spec, (state, state), false);
    }

    /// Boxes of nether bricks.
    pub(super) fn bricks(&mut self, boxes: &[[i32; 6]]) {
        for &b in boxes {
            self.boxed(b, self.p.bricks);
        }
    }

    /// Boxes of air.
    pub(super) fn air(&mut self, boxes: &[[i32; 6]]) {
        for &b in boxes {
            self.boxed(b, self.p.air);
        }
    }

    /// `placeBlock`.
    pub(super) fn set(&mut self, at: Pos, state: State) {
        self.frame.place(self.ctx, self.site, state, at);
    }

    /// `fillColumnDown` with nether bricks under every column of the rectangle
    /// `[x0, z0, x1, z1]`, from local y -1.
    pub(super) fn pillars(&mut self, [x0, z0, x1, z1]: [i32; 4]) {
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.frame
                    .fill_column_down(self.ctx, self.site, self.p.bricks, [x, -1, z]);
            }
        }
    }
}
