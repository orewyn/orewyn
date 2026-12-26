//! `MarsagliaPolarGaussian`: both generators draw normal values this way.

/// Draws a normal value, keeping the second value of each pair in `cache`.
pub(super) fn next_gaussian(cache: &mut Option<f64>, mut next_double: impl FnMut() -> f64) -> f64 {
    if let Some(value) = cache.take() {
        return value;
    }
    loop {
        let d = 2.0 * next_double() - 1.0;
        let e = 2.0 * next_double() - 1.0;
        let f = d * d + e * e;
        if f < 1.0 && f != 0.0 {
            // `StrictMath.log` is fdlibm; `crate::vanilla::worldgen::math::log` computes the same.
            let g = (-2.0 * crate::vanilla::worldgen::math::log(f) / f).sqrt();
            *cache = Some(e * g);
            return d * g;
        }
    }
}
