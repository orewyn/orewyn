//! `interval_select` and `find_top_surface`.

use super::node::Id;
use crate::vanilla::worldgen::math::floor;
use crate::vanilla::worldgen::math::java;

/// `IntervalSelectFunction`: picks one of several functions by which interval the input is in.
#[derive(Debug)]
pub(super) struct IntervalSelect {
    pub(super) input: Id,
    pub(super) thresholds: Vec<f32>,
    pub(super) samplers: Vec<Id>,
}

impl IntervalSelect {
    /// `selectSamplerIndex`.
    pub(super) fn select(&self, input: f32) -> usize {
        self.thresholds
            .iter()
            .position(|t| input < *t)
            .unwrap_or(self.samplers.len() - 1)
    }
}

/// `FindTopSurfaceFunction`: the highest probe Y (in steps of `cell_height`) where the
/// density is positive, starting under the upper bound.
#[derive(Debug)]
pub(super) struct FindTop {
    pub(super) density: Id,
    pub(super) upper_bound: Id,
    pub(super) lower_bound: i32,
    pub(super) cell_height: i32,
}

impl FindTop {
    pub(super) fn find_surface_from(
        &self,
        upper_bound: f32,
        mut density: impl FnMut(i32) -> f32,
    ) -> i32 {
        let top = floor(f64::from(upper_bound / java::i2f(self.cell_height))) * self.cell_height;
        if top <= self.lower_bound {
            return self.lower_bound;
        }
        let mut probe = top;
        while probe >= self.lower_bound {
            if density(probe) > 0.0 {
                return probe;
            }
            probe -= self.cell_height;
        }
        self.lower_bound
    }
}
