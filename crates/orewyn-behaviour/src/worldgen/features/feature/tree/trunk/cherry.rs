//! The cherry trunk.

use crate::vanilla::worldgen::features::provider::int_provider;
use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Trunk;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, dist_manhattan, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `cherry_trunk_placer`.
pub(super) struct Cherry {
    branch_count: IntProvider,
    horizontal_length: IntProvider,
    start: (i32, i32),
    end_offset: IntProvider,
}

impl Cherry {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let start = &v["branch_start_offset_from_top"];
        let bound = |k: &str| {
            start[k]
                .as_i64()
                .map(java::l2i)
                .ok_or_else(|| bad("branch_start_offset_from_top"))
        };
        Ok(Self {
            branch_count: int_provider(v, "branch_count")?,
            horizontal_length: int_provider(v, "branch_horizontal_length")?,
            start: (bound("min_inclusive")?, bound("max_inclusive")?),
            end_offset: int_provider(v, "branch_end_offset_from_top")?,
        })
    }

    #[allow(clippy::too_many_arguments, reason = "the Java method's parameters")]
    fn branch(
        &self,
        t: &Trunk,
        p: &mut Placer,
        tree_height: i32,
        origin: Pos,
        axis: &str,
        dir: Dir,
        offset: i32,
        middle_continues: bool,
    ) -> Attachment {
        let mut log = above(origin, offset);
        let end_offset = tree_height - 1 + self.end_offset.sample(p.random);
        let extend = middle_continues || end_offset < offset;
        let distance = self.horizontal_length.sample(p.random) + i32::from(extend);
        let end = above(rel(origin, dir, distance), end_offset);
        for _ in 0..(if extend { 2 } else { 1 }) {
            log = rel(log, dir, 1);
            t.place_log(p, log, Some(axis));
        }
        let vertical = if end[1] > log[1] { Dir::Up } else { Dir::Down };
        loop {
            let d = dist_manhattan(log, end);
            if d == 0 {
                return Attachment::new(above(end, 1), 0, false);
            }
            let chance = java::i2f((end[1] - log[1]).abs()) / java::i2f(d);
            let grow_vertically = p.random.next_float() < chance;
            log = rel(log, if grow_vertically { vertical } else { dir }, 1);
            t.place_log(p, log, if grow_vertically { None } else { Some(axis) });
        }
    }

    pub(super) fn place(
        &self,
        t: &Trunk,
        p: &mut Placer,
        tree_height: i32,
        origin: Pos,
    ) -> Vec<Attachment> {
        Trunk::place_below(p, [origin[0], origin[1] - 1, origin[2]]);
        let (lo, hi) = self.start;
        let sample = |r: &mut crate::vanilla::worldgen::random::WorldgenRandom,
                      lo: i32,
                      hi: i32| { r.next_int_bounded(hi - lo + 1) + lo };
        let first = 0.max(tree_height - 1 + sample(p.random, lo, hi));
        let mut second = 0.max(tree_height - 1 + sample(p.random, lo, hi - 1));
        if second >= first {
            second += 1;
        }
        let count = self.branch_count.sample(p.random);
        let middle = count == 3;
        let both = count >= 2;
        let trunk_height = if middle {
            tree_height
        } else if both {
            first.max(second) + 1
        } else {
            first + 1
        };
        for y in 0..trunk_height {
            t.place_log(p, above(origin, y), None);
        }
        let mut attachments = Vec::new();
        if middle {
            attachments.push(Attachment::new(above(origin, trunk_height), 0, false));
        }
        let dir = Dir::random_horizontal(p.random);
        let axis = dir.axis();
        attachments.push(self.branch(
            t,
            p,
            tree_height,
            origin,
            axis,
            dir,
            first,
            first < trunk_height - 1,
        ));
        if both {
            attachments.push(self.branch(
                t,
                p,
                tree_height,
                origin,
                axis,
                dir.opposite(),
                second,
                second < trunk_height - 1,
            ));
        }
        attachments
    }
}
