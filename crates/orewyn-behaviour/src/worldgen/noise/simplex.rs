//! `SimplexNoise`: simplex noise on doubles, used by the biome temperature and the End.

use super::Noise;
use super::gradient::GradientNoise;
use crate::vanilla::worldgen::math::floor;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

const SQRT_3: f64 = 1.732_050_807_568_877_2;
const F2: f64 = 0.5 * (SQRT_3 - 1.0);
const G2: f64 = (3.0 - SQRT_3) / 6.0;

/// `SimplexNoise`.
#[derive(Clone, Debug)]
pub struct SimplexNoise {
    base: GradientNoise,
}

impl SimplexNoise {
    /// `new SimplexNoise(random, discardNoiseOffset)`: with `true` the offsets are drawn and
    /// then zeroed.
    pub fn new<R: RandomSource>(random: &mut R, discard_noise_offset: bool) -> Self {
        let scale = if discard_noise_offset { 0.0 } else { 256.0 };
        Self {
            base: GradientNoise::with_offset_scale(random, scale),
        }
    }

    fn corner_noise_3d(index: i32, x: f64, y: f64, z: f64, base: f64) -> f64 {
        let t0 = base - x * x - y * y - z * z;
        if t0 < 0.0 {
            return 0.0;
        }
        let t0 = t0 * t0;
        let g = GradientNoise::gradient(index);
        t0 * t0 * (f64::from(g[0]) * x + f64::from(g[1]) * y + f64::from(g[2]) * z)
    }
}

impl Noise for SimplexNoise {
    fn get2(&self, xin: f64, yin: f64) -> f32 {
        let xin = xin + self.base.offset[0];
        let yin = yin + self.base.offset[1];
        let s = (xin + yin) * F2;
        let i = floor(xin + s);
        let j = floor(yin + s);
        let t = f64::from(i + j) * G2;
        let x0 = xin - (f64::from(i) - t);
        let y0 = yin - (f64::from(j) - t);
        let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
        let x1 = x0 - f64::from(i1) + G2;
        let y1 = y0 - f64::from(j1) + G2;
        let x2 = x0 - 1.0 + 2.0 * G2;
        let y2 = y0 - 1.0 + 2.0 * G2;
        let (ii, jj) = (i & 0xFF, j & 0xFF);
        let b = &self.base;
        let gi0 = b.permute(ii + b.permute(jj)) % 12;
        let gi1 = b.permute(ii + i1 + b.permute(jj + j1)) % 12;
        let gi2 = b.permute(ii + 1 + b.permute(jj + 1)) % 12;
        let n0 = Self::corner_noise_3d(gi0, x0, y0, 0.0, 0.5);
        let n1 = Self::corner_noise_3d(gi1, x1, y1, 0.0, 0.5);
        let n2 = Self::corner_noise_3d(gi2, x2, y2, 0.0, 0.5);
        java::d2f(70.0 * (n0 + n1 + n2))
    }

    fn get3(&self, xin: f64, yin: f64, zin: f64) -> f32 {
        let xin = xin + self.base.offset[0];
        let yin = yin + self.base.offset[1];
        let zin = zin + self.base.offset[2];
        let s = (xin + yin + zin) * 0.333_333_333_333_333_3;
        let i = floor(xin + s);
        let j = floor(yin + s);
        let k = floor(zin + s);
        let t = f64::from(i + j + k) * 0.166_666_666_666_666_66;
        let x0 = xin - (f64::from(i) - t);
        let y0 = yin - (f64::from(j) - t);
        let z0 = zin - (f64::from(k) - t);
        let ((i1, j1, k1), (i2, j2, k2)) = if x0 >= y0 {
            if y0 >= z0 {
                ((1, 0, 0), (1, 1, 0))
            } else if x0 >= z0 {
                ((1, 0, 0), (1, 0, 1))
            } else {
                ((0, 0, 1), (1, 0, 1))
            }
        } else if y0 < z0 {
            ((0, 0, 1), (0, 1, 1))
        } else if x0 < z0 {
            ((0, 1, 0), (0, 1, 1))
        } else {
            ((0, 1, 0), (1, 1, 0))
        };
        let g3 = 0.166_666_666_666_666_66;
        let (x1, y1, z1) = (
            x0 - f64::from(i1) + g3,
            y0 - f64::from(j1) + g3,
            z0 - f64::from(k1) + g3,
        );
        let h = 0.333_333_333_333_333_3;
        let (x2, y2, z2) = (
            x0 - f64::from(i2) + h,
            y0 - f64::from(j2) + h,
            z0 - f64::from(k2) + h,
        );
        let (x3, y3, z3) = (x0 - 1.0 + 0.5, y0 - 1.0 + 0.5, z0 - 1.0 + 0.5);
        let (ii, jj, kk) = (i & 0xFF, j & 0xFF, k & 0xFF);
        let b = &self.base;
        let gi0 = b.permute(ii + b.permute(jj + b.permute(kk))) % 12;
        let gi1 = b.permute(ii + i1 + b.permute(jj + j1 + b.permute(kk + k1))) % 12;
        let gi2 = b.permute(ii + i2 + b.permute(jj + j2 + b.permute(kk + k2))) % 12;
        let gi3 = b.permute(ii + 1 + b.permute(jj + 1 + b.permute(kk + 1))) % 12;
        let n0 = Self::corner_noise_3d(gi0, x0, y0, z0, 0.6);
        let n1 = Self::corner_noise_3d(gi1, x1, y1, z1, 0.6);
        let n2 = Self::corner_noise_3d(gi2, x2, y2, z2, 0.6);
        let n3 = Self::corner_noise_3d(gi3, x3, y3, z3, 0.6);
        java::d2f(32.0 * (n0 + n1 + n2 + n3))
    }
}
