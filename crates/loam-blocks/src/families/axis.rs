//! Logs, pillars and chains: the axis of the clicked side.

use loam_vanilla_gen::features::State;
use loam_world::behaviour::{Pos, Side};

use crate::family::{Family, Place};

pub(crate) struct Pillar;

impl Family for Pillar {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let axis = match cx.face {
            Side::Down | Side::Up => "y",
            Side::North | Side::South => "z",
            Side::West | Side::East => "x",
        };
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "axis", axis))])
    }
}
