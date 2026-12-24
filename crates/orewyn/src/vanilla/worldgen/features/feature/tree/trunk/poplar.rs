//! The poplar trunk.

use super::Trunk;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, below, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::IntProvider;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{RandomSource, shuffle};

/// `Direction.allShuffled(random)` without the vertical directions.
fn shuffled_horizontal<R: RandomSource>(random: &mut R) -> Vec<Dir> {
    let mut all = Dir::ALL.to_vec();
    shuffle(&mut all, random);
    all.retain(|d| !matches!(d, Dir::Down | Dir::Up));
    all
}

pub(super) fn place(
    t: &Trunk,
    p: &mut Placer,
    above_branches: &IntProvider,
    amount: &IntProvider,
    tree_height: i32,
    origin: Pos,
) -> Vec<Attachment> {
    Trunk::place_below(p, below(origin));
    let up_to = tree_height - above_branches.sample(p.random);
    for y in 0..tree_height {
        t.place_log(p, above(origin, y), None);
        let dirs = shuffled_horizontal(p.random);
        if up_to - 1 == y {
            let branches = amount.sample(p.random);
            for dir in dirs.iter().take(java::index(branches)) {
                t.place_log(p, rel(above(origin, y), *dir, 1), Some(dir.axis()));
            }
        }
    }
    vec![Attachment::new(above(origin, up_to), 0, false)]
}
