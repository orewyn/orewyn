//! A bobber in the water: it floats, and dips while a plugin's fish is on it.

use super::super::launch::unit;
use super::{Bobber, between};
use crate::kernel::drops::block_of;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

/// The entity data index of whether a fish has bitten.
const BITING: u8 = 9;

/// One tick of a bobber in the water.
pub(super) fn float(bobber: &mut Bobber, depth: f64, position: [f64; 3], velocity: &mut [f64; 3]) {
    let block = block_of(position);
    let mut off = position[1] + velocity[1] - f64::from(block[1]) - depth;
    if off.abs() < 0.01 {
        off += off.signum() * 0.1;
    }
    *velocity = [
        velocity[0] * 0.9,
        velocity[1] - off * unit(&mut bobber.random) * 0.2,
        velocity[2] * 0.9,
    ];
    if depth > 0.0 && bobber.baited.is_some() {
        // The bite drags the bobber down.
        velocity[1] -= 0.1 * unit(&mut bobber.random) * unit(&mut bobber.random);
    }
}

impl State {
    pub(super) fn show_biting(&mut self, bobber: &Bobber, biting: bool) {
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.describe(vec![(BITING, MetadataValue::Bool(biting))]);
        }
    }
}

/// How fast a bite pulls the bobber down.
pub(super) fn dip(bobber: &mut Bobber) -> f64 {
    -0.4 * f64::from(between(&mut bobber.random, 0.6, 1.0))
}
