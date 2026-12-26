//! The cherry foliage placer.

use crate::vanilla::worldgen::features::provider::{float, int_provider};
use serde_json::Value;

use super::shapes::Args;
use super::{leaves_row, try_place_leaf};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, dist_manhattan, off, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::IntProvider;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// The config of `cherry_foliage_placer`.
pub(in crate::vanilla::worldgen::features::feature::tree) struct Cherry {
    pub height: IntProvider,
    wide_bottom_hole: f32,
    corner_hole: f32,
    hanging: f32,
    hanging_extension: f32,
}

impl Cherry {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            height: int_provider(v, "height")?,
            wide_bottom_hole: float(v, "wide_bottom_layer_hole_chance")?,
            corner_hole: float(v, "corner_hole_chance")?,
            hanging: float(v, "hanging_leaves_chance")?,
            hanging_extension: float(v, "hanging_leaves_extension_chance")?,
        })
    }

    fn skip(&self, r: &mut WorldgenRandom, dx: i32, y: i32, dz: i32, cr: i32) -> bool {
        if y == -1 && (dx == cr || dz == cr) && r.next_float() < self.wide_bottom_hole {
            return true;
        }
        let corner = dx == cr && dz == cr;
        if cr > 2 {
            corner || (dx + dz > cr * 2 - 2 && r.next_float() < self.corner_hole)
        } else {
            corner && r.next_float() < self.corner_hole
        }
    }

    fn row(&self, p: &mut Placer, origin: Pos, cr: i32, y: i32, dt: bool) {
        leaves_row(p, origin, cr, y, dt, |r, dx, y, dz| {
            let (mx, mz) = if dt {
                (dx.abs().min((dx - 1).abs()), dz.abs().min((dz - 1).abs()))
            } else {
                (dx.abs(), dz.abs())
            };
            self.skip(r, mx, y, mz, cr)
        });
    }

    /// Places a row of leaves with leaves that hang below it.
    fn row_hanging(&self, p: &mut Placer, origin: Pos, cr: i32, y: i32, dt: bool) {
        self.row(p, origin, cr, y, dt);
        let extra = i32::from(dt);
        let log = [origin[0], origin[1] - 1, origin[2]];
        for along in Dir::HORIZONTAL {
            let to_edge = along.clockwise();
            let positive = matches!(to_edge, Dir::South | Dir::East);
            let offset_to_edge = if positive { cr + extra } else { cr };
            let mut pos = off(origin, 0, y - 1, 0);
            pos = rel(pos, to_edge, offset_to_edge);
            pos = rel(pos, along, -cr);
            let mut along_edge = -cr;
            while along_edge < cr + extra {
                let leaves_above = p.foliage.contains(above(pos, 1));
                if leaves_above && Self::extension(p, self.hanging, log, pos) {
                    let down = [pos[0], pos[1] - 1, pos[2]];
                    Self::extension(p, self.hanging_extension, log, down);
                }
                along_edge += 1;
                pos = rel(pos, along, 1);
            }
        }
    }

    fn extension(p: &mut Placer, chance: f32, log: Pos, pos: Pos) -> bool {
        if dist_manhattan(pos, log) >= 7 {
            return false;
        }
        if p.random.next_float() > chance {
            return false;
        }
        try_place_leaf(p, pos)
    }

    pub(super) fn create(&self, p: &mut Placer, a: &Args) {
        let dt = a.att.double_trunk();
        let fp = above(a.att.pos, a.offset);
        let cr = a.leaf_radius + a.att.radius_offset - 1;
        let h = a.foliage_height + a.att.height_offset;
        self.row(p, fp, cr - 2, h - 3, dt);
        self.row(p, fp, cr - 1, h - 4, dt);
        for y in (0..=h - 5).rev() {
            self.row(p, fp, cr, y, dt);
        }
        self.row_hanging(p, fp, cr, -1, dt);
        self.row_hanging(p, fp, cr - 1, -2, dt);
    }
}
