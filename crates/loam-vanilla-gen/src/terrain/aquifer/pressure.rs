//! `calculatePressure`: how hard the wall between two aquifers pushes back.

use super::FluidStatus;
use super::noise_based::NoiseBasedAquifer;

impl NoiseBasedAquifer {
    /// `calculatePressure`; `barrier` caches the barrier noise for this position.
    pub(super) fn pressure(
        &self,
        pos: [i32; 3],
        barrier: &mut Option<f64>,
        s1: &FluidStatus,
        s2: &FluidStatus,
    ) -> f64 {
        let y = pos[1];
        let (t1, t2) = (s1.at(y), s2.at(y));
        if (t1.is("minecraft:lava") && t2.is("minecraft:water"))
            || (t1.is("minecraft:water") && t2.is("minecraft:lava"))
        {
            return 2.0;
        }
        let diff = (s1.fluid_level.wrapping_sub(s2.fluid_level)).wrapping_abs();
        if diff == 0 {
            return 0.0;
        }
        let average = 0.5 * f64::from(s1.fluid_level.wrapping_add(s2.fluid_level));
        let above = f64::from(y) + 0.5 - average;
        let base = f64::from(diff) / 2.0;
        let edge = base - above.abs();
        let gradient = if above > 0.0 {
            let c = 0.0 + edge;
            if c > 0.0 { c / 1.5 } else { c / 2.5 }
        } else {
            let c = 3.0 + edge;
            if c > 0.0 { c / 3.0 } else { c / 10.0 }
        };
        let noise = if (-2.0..=2.0).contains(&gradient) {
            *barrier.get_or_insert_with(|| {
                f64::from(self.c.barrier.sample_value(pos[0], pos[1], pos[2]))
            })
        } else {
            0.0
        };
        2.0 * (noise + gradient)
    }
}
