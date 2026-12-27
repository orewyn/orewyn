//! The upwards branching trunk.

use crate::vanilla::worldgen::features::provider::int_provider;
use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{Trunk, block_set};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `upwards_branching_trunk_placer`.
pub(super) struct Upwards {
    extra_steps: IntProvider,
    branch_chance: f32,
    extra_length: IntProvider,
    can_grow_through: BlockSet,
}

impl Upwards {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            extra_steps: int_provider(v, "extra_branch_steps")?,
            branch_chance: java::d2f(
                v["place_branch_per_log_probability"]
                    .as_f64()
                    .ok_or_else(|| bad("place_branch_per_log_probability"))?,
            ),
            extra_length: int_provider(v, "extra_branch_length")?,
            can_grow_through: block_set(v, "can_grow_through")?,
        })
    }

    pub(super) fn grows_through(&self, p: &Placer, pos: Pos) -> bool {
        self.can_grow_through.contains(&p.region.shared, p.get(pos))
    }

    #[allow(clippy::too_many_arguments, reason = "the Java method's parameters")]
    fn branch(
        t: &Trunk,
        p: &mut Placer,
        tree_height: i32,
        out: &mut Vec<Attachment>,
        log: Pos,
        current_height: i32,
        dir: Dir,
        branch_pos: i32,
        mut steps: i32,
    ) {
        let mut height_along = current_height + branch_pos;
        let step = dir.step();
        let (mut x, mut z) = (log[0], log[2]);
        let mut index = branch_pos;
        while index < tree_height && steps > 0 {
            if index >= 1 {
                let h = current_height + index;
                x += step[0];
                z += step[2];
                height_along = h;
                if t.place_log(p, [x, h, z], None) {
                    height_along = h + 1;
                }
                out.push(Attachment::new([x, h, z], 0, false));
            }
            index += 1;
            steps -= 1;
        }
        if height_along - current_height > 1 {
            let foliage = [x, height_along, z];
            out.push(Attachment::new(foliage, 0, false));
            out.push(Attachment::new([x, height_along - 2, z], 0, false));
        }
    }

    pub(super) fn place(
        &self,
        t: &Trunk,
        p: &mut Placer,
        tree_height: i32,
        origin: Pos,
    ) -> Vec<Attachment> {
        let mut attachments = Vec::new();
        for height_pos in 0..tree_height {
            let current = origin[1] + height_pos;
            let log = [origin[0], current, origin[2]];
            if t.place_log(p, log, None)
                && height_pos < tree_height - 1
                && p.random.next_float() < self.branch_chance
            {
                let dir = Dir::random_horizontal(p.random);
                let len = self.extra_length.sample(p.random);
                let branch_pos = 0.max(len - self.extra_length.sample(p.random) - 1);
                let steps = self.extra_steps.sample(p.random);
                Self::branch(
                    t,
                    p,
                    tree_height,
                    &mut attachments,
                    log,
                    current,
                    dir,
                    branch_pos,
                    steps,
                );
            }
            if height_pos == tree_height - 1 {
                attachments.push(Attachment::new(
                    [origin[0], current + 1, origin[2]],
                    0,
                    false,
                ));
            }
        }
        attachments
    }
}
