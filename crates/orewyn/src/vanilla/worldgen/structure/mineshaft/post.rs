//! `postProcess` of the room, the crossing, the stairs and the corridor.

use super::Kind;
use super::piece::Piece;
use crate::vanilla::worldgen::features::StructureEntity;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::coded::{BoxSpec, Brush};
use crate::vanilla::worldgen::structure::geom::BBox;
use crate::vanilla::worldgen::structure::piece::Site;

const LOOT: &str = "minecraft:chests/abandoned_mineshaft";

impl Piece {
    /// The blocks of the piece that lie in the chunk.
    pub(super) fn place_blocks(&self, ctx: &mut Ctx<'_>, site: &Site) {
        let mut brush = Brush {
            frame: &self.frame,
            ctx,
            site,
        };
        match self.kind {
            Kind::Room => self.room(&mut brush),
            Kind::Crossing { two_floors, .. } => self.crossing(&mut brush, two_floors),
            Kind::Stairs(_) => stairs(&mut brush),
            Kind::Corridor { rails, spiders, .. } => self.corridor(&mut brush, rails, spiders),
        }
    }

    fn room(&self, brush: &mut Brush<'_, '_, '_>) {
        let BBox { min, max } = self.frame.bbox();
        let floor = min[1] + 1;
        let top = (min[1] + 3).min(max[1]);
        brush.hollow([min[0], floor, min[2]], [max[0], top, max[2]]);
        for e in self.entrances.iter() {
            brush.hollow([e.min[0], e.max[1] - 2, e.min[2]], e.max);
        }
        let air = brush.state("minecraft:cave_air", &[]);
        let dome = BoxSpec([min[0], min[1] + 4, min[2]], max);
        self.frame.dome(brush.ctx, brush.site, dome, air, false);
    }

    fn crossing(&self, brush: &mut Brush<'_, '_, '_>, two_floors: bool) {
        let BBox { min, max } = self.frame.bbox();
        let ([x0, y0, z0], [x1, y1, z1]) = (min, max);
        let mut cross = |low: i32, high: i32| {
            brush.hollow([x0 + 1, low, z0], [x1 - 1, high, z1]);
            brush.hollow([x0, low, z0 + 1], [x1, high, z1 - 1]);
        };
        if two_floors {
            cross(y0, y0 + 2);
            cross(y1 - 2, y1);
            brush.hollow([x0 + 1, y0 + 3, z0 + 1], [x1 - 1, y0 + 3, z1 - 1]);
        } else {
            cross(y0, y1);
        }
        let planks = brush.state(self.planks(), &[]);
        for (x, z) in [
            (x0 + 1, z0 + 1),
            (x0 + 1, z1 - 1),
            (x1 - 1, z0 + 1),
            (x1 - 1, z1 - 1),
        ] {
            // A pillar under a roof.
            if !brush.frame.is_air(brush.ctx, brush.site, [x, y1 + 1, z]) {
                brush.fill(planks, [x, y0, z], [x, y1, z]);
            }
        }
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.floor_plank(brush, [x, y0 - 1, z]);
            }
        }
    }
}

fn stairs(brush: &mut Brush<'_, '_, '_>) {
    brush.hollow([0, 5, 0], [2, 7, 1]);
    brush.hollow([0, 0, 7], [2, 2, 8]);
    for i in 0..5 {
        let low = 5 - i - i32::from(i < 4);
        brush.hollow([0, low, 2 + i], [2, 7 - i, 2 + i]);
    }
}

impl Piece {
    fn corridor(&self, brush: &mut Brush<'_, '_, '_>, rails: bool, spiders: bool) {
        let sections = self.sections();
        let length = sections * 5 - 1;
        let air = brush.state("minecraft:cave_air", &[]);
        brush.fill(air, [0, 0, 0], [2, 1, length]);
        let (frame, site) = (brush.frame, brush.site);
        let roof = BoxSpec([0, 2, 0], [2, 2, length]);
        frame.maybe_box(brush.ctx, site, (0.8, false), roof, (air, air), false);
        if spiders {
            let web = brush.state("minecraft:cobweb", &[]);
            let low = BoxSpec([0, 0, 0], [2, 1, length]);
            frame.maybe_box(brush.ctx, site, (0.6, true), low, (web, air), false);
        }
        let key = self.frame.bbox().min;
        // Vanilla remembers that the spawner is placed; a served chunk cannot, so one chunk
        // is chosen for it.
        let (mut spider_due, holder) = match brush.ctx.region.placed_once() {
            Some(done) => (spiders && !done.contains(&key), true),
            None => (spiders, self.holds_spawner(brush)),
        };
        for section in 0..sections {
            let z = 2 + section * 5;
            self.support(brush, z);
            cobwebs(brush, z);
            for at in [[2, 0, z - 1], [0, 0, z + 1]] {
                if brush.ctx.random.next_int_bounded(100) == 0 {
                    chest_cart(brush, at);
                }
            }
            if spider_due && spawner(brush, z, holder) {
                spider_due = false;
                if let Some(done) = brush.ctx.region.placed_once() {
                    done.insert(key);
                }
            }
        }
        let planks = brush.state(self.planks(), &[]);
        for x in 0..=2 {
            for z in 0..=length {
                Self::floor_plank_at(brush, planks, [x, -1, z]);
            }
        }
        self.pillars(brush, 2);
        if sections > 1 {
            self.pillars(brush, length - 2);
        }
        if rails {
            rail_line(brush, length);
        }
    }

    /// Whether this chunk is the one that may place the spider spawner: the one that holds
    /// the middle of the first section.
    // ponytail: vanilla gives the spawner to whichever chunk of the corridor is decorated
    // first, which would differ between worker counts. Upgrade path: none while chunks are
    // decorated on their own (ADR 0410).
    fn holds_spawner(&self, brush: &Brush<'_, '_, '_>) -> bool {
        let [x, _, z] = self.frame.world([1, 0, 2]);
        let [_, y, _] = brush.site.chunk_box.min;
        brush.site.chunk_box.contains([x, y, z])
    }
}

/// A cave spider spawner near `z`; false when this section has no room for it here. A chunk
/// that may not place it draws as vanilla does before the spawner exists.
fn spawner(brush: &mut Brush<'_, '_, '_>, z: i32, holder: bool) -> bool {
    let at = [1, 0, z - 1 + brush.ctx.random.next_int_bounded(3)];
    let pos = brush.frame.world(at);
    if !holder
        || !brush.site.chunk_box.contains(pos)
        || !brush.frame.is_interior(brush.ctx, brush.site, at)
    {
        return false;
    }
    let state = brush.state("minecraft:spawner", &[]);
    brush.ctx.region.set(pos[0], pos[1], pos[2], state);
    brush
        .ctx
        .region
        .set_spawner_mob(pos, "minecraft:cave_spider");
    true
}

/// A chest minecart on a rail, where the corridor has room for one.
fn chest_cart(brush: &mut Brush<'_, '_, '_>, at: [i32; 3]) {
    let (frame, site) = (brush.frame, brush.site);
    let below = [at[0], at[1] - 1, at[2]];
    if !site.chunk_box.contains(frame.world(at))
        || !frame.is_air(brush.ctx, site, at)
        || frame.is_air(brush.ctx, site, below)
    {
        return;
    }
    let shape = if brush.ctx.random.next_boolean() {
        "north_south"
    } else {
        "east_west"
    };
    let rail = brush.state("minecraft:rail", &[("shape", shape)]);
    brush.set(rail, at);
    let seed = brush.ctx.random.next_long();
    brush.ctx.region.add_entity(StructureEntity::ChestCart {
        at: frame.world(at),
        loot_table: LOOT,
        seed,
    });
}

fn rail_line(brush: &mut Brush<'_, '_, '_>, length: i32) {
    let rail = brush.state("minecraft:rail", &[("shape", "north_south")]);
    for z in 0..=length {
        let (frame, site) = (brush.frame, brush.site);
        let floor = frame.get(brush.ctx, site, [1, -1, z]);
        let solid = floor.is_some_and(|s| solid_render(brush.ctx, s));
        if solid {
            let inside = frame.is_interior(brush.ctx, site, [1, 0, z]);
            let chance = if inside { 0.7 } else { 0.9 };
            frame.maybe_place(brush.ctx, site, chance, rail, [1, 0, z]);
        }
    }
}

fn solid_render(ctx: &Ctx<'_>, state: u32) -> bool {
    let registry = &ctx.region.shared.registry;
    !registry.has(state, crate::vanilla::worldgen::features::flag::AIR)
        && registry.has(
            state,
            crate::vanilla::worldgen::features::flag::SOLID_RENDER,
        )
}

fn cobwebs(brush: &mut Brush<'_, '_, '_>, z: i32) {
    let web = brush.state("minecraft:cobweb", &[]);
    for (chance, dz) in [(0.1, 1), (0.05, 2)] {
        for offset in [-dz, dz] {
            for x in [0, 2] {
                super::support::cobweb(brush, web, chance, [x, 2, z + offset]);
            }
        }
    }
}
