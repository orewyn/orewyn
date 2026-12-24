//! The batch path of Perlin and smeared Perlin noise over a volume.
//!
//! Vanilla computes the Y part of each corner dot product apart from the XZ part, and
//! reuses the XZ part while the lattice Y stays the same, so the sums round differently
//! from the single point path. This code keeps that order.
//!
//! The Y part is the same for every column of the volume, so it is computed once
//! (`rows`). Then only the corners and the blend are left. [`scalar`] does them point by
//! point and is the reference; `simd` does a row in each lane, on AVX2 and AVX-512, and
//! must give the same bits ([ADR 0361]).
//!
//! [ADR 0361]: ../../../../../docs/adr/0361-noise-volumes-blend-rows-in-simd-lanes.md

mod rows;
mod scalar;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod simd;

#[cfg(test)]
mod tests;

use crate::vanilla::worldgen::math::java;
use std::sync::LazyLock;

use fearless_simd::Level;

use super::gradient::GradientNoise;
use crate::vanilla::worldgen::math::{floor, smoothstep};
use crate::vanilla::worldgen::volume::Volume;
use rows::Rows;

/// The instruction set of this CPU, picked once.
static LEVEL: LazyLock<Level> = LazyLock::new(Level::new);

/// `computeFudgeY`: the Y offset that smearing subtracts.
pub(super) fn compute_fudge_y(original_y: f64, relative_y: f64, fudge_y_scale: f64) -> f64 {
    let limit = if original_y >= 0.0 && original_y < relative_y {
        original_y
    } else {
        relative_y
    };
    f64::from(floor(limit / fudge_y_scale + f64::from(1.0e-7_f32))) * fudge_y_scale
}

/// One noise over one volume.
struct Pass<'a> {
    noise: &'a GradientNoise,
    fudge_y_scale: Option<f64>,
    volume: &'a Volume,
    xz_scale: f64,
    y_scale: f64,
    amplitude: f32,
}

/// What all points of one column of a volume share.
#[derive(Clone, Copy)]
struct Column {
    /// The permuted lattice X of the two X sides of the cell.
    lattice: (i32, i32),
    floor_z: i32,
    rx: f32,
    rz: f32,
    alpha_x: f32,
    alpha_z: f32,
}

impl Pass<'_> {
    /// The column at `index`, counted with Z fastest, as the buffer is.
    fn column(&self, index: usize) -> Column {
        let (n, volume) = (self.noise, self.volume);
        let (ix, iz) = (index / volume.size_z, index % volume.size_z);
        let x = GradientNoise::wrap(f64::from(volume.block_x(ix)) * self.xz_scale) + n.offset[0];
        let z = GradientNoise::wrap(f64::from(volume.block_z(iz)) * self.xz_scale) + n.offset[2];
        let (floor_x, floor_z) = (floor(x), floor(z));
        let rx = java::d2f(x - f64::from(floor_x));
        let rz = java::d2f(z - f64::from(floor_z));
        Column {
            lattice: (n.permute(floor_x), n.permute(floor_x.wrapping_add(1))),
            floor_z,
            rx,
            rz,
            alpha_x: smoothstep(rx),
            alpha_z: smoothstep(rz),
        }
    }

    /// The XZ dot products and Y gradient components of the eight corners of the cell of
    /// `column` at `floor_y`. Corner order: 000, 100, 010, 110, 001, 101, 011, 111.
    #[inline]
    fn corners(&self, column: &Column, floor_y: i32) -> ([f32; 8], [f32; 8]) {
        let n = self.noise;
        let (x0, x1) = column.lattice;
        let (rx, rz) = (column.rx, column.rz);
        let xy00 = n.permute(x0.wrapping_add(floor_y));
        let xy01 = n.permute(x0.wrapping_add(floor_y).wrapping_add(1));
        let xy10 = n.permute(x1.wrapping_add(floor_y));
        let xy11 = n.permute(x1.wrapping_add(floor_y).wrapping_add(1));
        let corner = |xy: i32, dz: i32, fx: f32, fz: f32| {
            let g = n.permute_to_grad(xy.wrapping_add(column.floor_z).wrapping_add(dz));
            (g[0] * fx + g[2] * fz, g[1])
        };
        let c = [
            corner(xy00, 0, rx, rz),
            corner(xy10, 0, rx - 1.0, rz),
            corner(xy01, 0, rx, rz),
            corner(xy11, 0, rx - 1.0, rz),
            corner(xy00, 1, rx, rz - 1.0),
            corner(xy10, 1, rx - 1.0, rz - 1.0),
            corner(xy01, 1, rx, rz - 1.0),
            corner(xy11, 1, rx - 1.0, rz - 1.0),
        ];
        (c.map(|c| c.0), c.map(|c| c.1))
    }
}

/// `PerlinNoise.addToVolume` and, with `fudge_y_scale`, `SmearedPerlinNoise.addToVolume`.
pub(super) fn sample_volume(
    noise: &GradientNoise,
    fudge_y_scale: Option<f64>,
    buffer: &mut [f32],
    volume: &Volume,
    xz_scale: f64,
    y_scale: f64,
    amplitude: f32,
) {
    let pass = Pass {
        noise,
        fudge_y_scale,
        volume,
        xz_scale,
        y_scale,
        amplitude,
    };
    sample_at(Some(*LEVEL), &pass, buffer);
}

/// Volumes with fewer rows than this are faster point by point than a vector at a time.
const MIN_ROWS: usize = 4;

/// Runs `pass` with the instructions of `level`: AVX-512 or AVX2 where it has them, else
/// the scalar code.
fn sample_at(level: Option<Level>, pass: &Pass, buffer: &mut [f32]) {
    let level = level.filter(|_| pass.volume.size_y >= MIN_ROWS);
    let columns = pass.volume.size_x * pass.volume.size_z;
    let mut start = 0;
    while start < pass.volume.size_y {
        let rows = Rows::new(pass, start);
        if !level.is_some_and(|level| simd_rows(level, pass, &rows, buffer)) {
            scalar::sample(pass, &rows, 0..columns, buffer);
        }
        start += rows::ROWS;
    }
}

/// Runs the SIMD kernel, if `level` has one.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn simd_rows(level: Level, pass: &Pass, rows: &Rows, buffer: &mut [f32]) -> bool {
    use fearless_simd::Simd;
    if let Some(s) = level.as_avx512() {
        s.vectorize(
            #[inline(always)]
            || simd::sample(s, pass, rows, buffer),
        );
    } else if let Some(s) = level.as_avx2() {
        s.vectorize(
            #[inline(always)]
            || simd::sample(s, pass, rows, buffer),
        );
    } else {
        return false;
    }
    true
}

/// Only x86 has a kernel.
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn simd_rows(_: Level, _: &Pass, _: &Rows, _: &mut [f32]) -> bool {
    false
}
