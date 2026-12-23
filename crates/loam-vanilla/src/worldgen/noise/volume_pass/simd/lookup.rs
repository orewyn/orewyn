//! A table of 16 floats read at a vector of indices, which the portable vector types lack.

use fearless_simd::prelude::*;

/// An instruction set that can read a table of 16 floats in registers.
pub(in super::super) trait Lookup: Simd {
    /// `table[i & 15]` for each of the first `Self::f32s::LEN` indices `i`.
    fn lookup(self, table: &[f32; 16], indices: &[i32]) -> Self::f32s;
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86 {
    use fearless_simd::prelude::*;
    use fearless_simd::{Avx2, Avx512, f32x8, f32x16, i32x8, i32x16};

    use super::Lookup;

    #[cfg(target_arch = "x86")]
    use core::arch::x86 as arch;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64 as arch;

    fearless_simd::kernel!(
        #[inline(always)]
        fn lookup_avx2(
            avx2: Avx2,
            low: f32x8<Avx2>,
            high: f32x8<Avx2>,
            at: i32x8<Avx2>,
        ) -> f32x8<Avx2> {
            use arch::{
                _mm256_blendv_ps, _mm256_castsi256_ps, _mm256_permutevar8x32_ps, _mm256_slli_epi32,
            };
            let at = at.into();
            // The permute reads the low three bits; bit 3, moved to the sign, picks the half.
            let from_high = _mm256_castsi256_ps(_mm256_slli_epi32::<28>(at));
            _mm256_blendv_ps(
                _mm256_permutevar8x32_ps(low.into(), at),
                _mm256_permutevar8x32_ps(high.into(), at),
                from_high,
            )
            .simd_into(avx2)
        }
    );

    fearless_simd::kernel!(
        #[inline(always)]
        fn lookup_avx512(
            avx512: Avx512,
            table: f32x16<Avx512>,
            at: i32x16<Avx512>,
        ) -> f32x16<Avx512> {
            arch::_mm512_permutexvar_ps(at.into(), table.into()).simd_into(avx512)
        }
    );

    impl Lookup for Avx2 {
        #[inline(always)]
        fn lookup(self, table: &[f32; 16], indices: &[i32]) -> Self::f32s {
            let low = f32x8::from_slice(self, &table[..8]);
            let high = f32x8::from_slice(self, &table[8..]);
            lookup_avx2(self, low, high, i32x8::from_slice(self, &indices[..8]))
        }
    }

    impl Lookup for Avx512 {
        #[inline(always)]
        fn lookup(self, table: &[f32; 16], indices: &[i32]) -> Self::f32s {
            let table = f32x16::from_slice(self, table);
            lookup_avx512(self, table, i32x16::from_slice(self, &indices[..16]))
        }
    }
}
