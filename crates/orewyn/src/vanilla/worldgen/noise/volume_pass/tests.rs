//! Each SIMD path against the scalar one, by bits.

use fearless_simd::Level;
use proptest::prelude::*;

use super::{Pass, sample_at};
use crate::vanilla::worldgen::noise::GradientNoise;
use crate::vanilla::worldgen::random::XoroshiroRandom;
use crate::vanilla::worldgen::volume::Volume;

/// The levels of this CPU that have a kernel. A level without one runs the scalar code.
fn levels() -> Vec<Level> {
    let best = Level::new();
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let avx2 = best.as_avx2().map(Level::Avx2);
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let avx2 = None;
    avx2.into_iter().chain([best]).collect()
}

/// A coordinate near the origin, or far enough that the noise wraps it.
fn coordinate() -> impl Strategy<Value = i32> {
    prop_oneof![-1000..1000, any::<i32>()]
}

fn run(level: Option<Level>, pass: &Pass) -> Vec<u32> {
    // Not zero, so that a path that stores and does not add is caught.
    let mut buffer = vec![0.25_f32; pass.volume.size()];
    sample_at(level, pass, &mut buffer);
    buffer.iter().map(|v| v.to_bits()).collect()
}

proptest! {
    #[test]
    fn simd_equals_scalar(
        seed in any::<i64>(),
        size in (1usize..20, prop_oneof![1usize..50, 60usize..140], 1usize..8),
        min in (coordinate(), coordinate(), coordinate()),
        step in (1i32..9, 1i32..9, 1i32..9),
        scale in (1.0e-4_f64..300.0, 1.0e-4_f64..300.0),
        fudge in proptest::option::of(1.0e-3_f64..10.0),
        amplitude in -8.0_f32..8.0,
    ) {
        let noise = GradientNoise::new(&mut XoroshiroRandom::new(seed));
        let mut volume = Volume::new([size.0, size.1, size.2], [min.0, min.1, min.2]);
        (volume.step_x, volume.step_y, volume.step_z) = step;
        let pass = Pass {
            noise: &noise,
            fudge_y_scale: fudge,
            volume: &volume,
            xz_scale: scale.0,
            y_scale: scale.1,
            amplitude,
        };
        let expected = run(None, &pass);
        for level in levels() {
            prop_assert_eq!(&run(Some(level), &pass), &expected, "{:?}", level);
        }
    }
}
