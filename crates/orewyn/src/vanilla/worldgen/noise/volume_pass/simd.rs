//! One row in each lane. A column has one cell in X and Z, so its XZ dot products are a
//! table with one entry for each of the 16 gradients. Each point then looks up its eight
//! corners by their hashes and blends them. The operations are those of the scalar code,
//! in the same order, with no fused multiply-add, so the bits are the same.

#![allow(
    clippy::inline_always,
    reason = "a kernel must be inlined into the function that enables its instructions"
)]

use crate::vanilla::worldgen::math::java;
use fearless_simd::prelude::*;

use super::rows::{ROWS, Rows};
use super::{Column, Pass};
use crate::vanilla::worldgen::math::lerp3;
use crate::vanilla::worldgen::noise::gradient::GradientNoise;

mod lookup;
pub(super) use lookup::Lookup;

/// The hashes of the eight corners of each row of a column.
type Hashes = [[i32; ROWS]; 8];

/// The XZ dot products of a column, for each side of the cell in X and in Z and for each
/// gradient, and the Y component of each gradient.
struct Tables {
    dxz: [[f32; 16]; 4],
    gy: [f32; 16],
}

impl Tables {
    #[inline(always)]
    fn new(column: &Column) -> Self {
        let sides = [
            (column.rx, column.rz),
            (column.rx - 1.0, column.rz),
            (column.rx, column.rz - 1.0),
            (column.rx - 1.0, column.rz - 1.0),
        ];
        let g = |i: usize| GradientNoise::gradient(java::count(i));
        Self {
            dxz: sides.map(|(fx, fz)| std::array::from_fn(|i| g(i)[0] * fx + g(i)[2] * fz)),
            gy: std::array::from_fn(|i| g(i)[1]),
        }
    }
}

/// Fills `hashes` for the rows of `column`. Corner order: 000, 100, 010, 110, 001, ...
#[inline(always)]
fn hash(pass: &Pass, rows: &Rows, column: &Column, hashes: &mut Hashes) {
    let n = pass.noise;
    let (x0, x1) = column.lattice;
    let mut last_floor_y = None;
    let mut corner = [0; 8];
    for (row, &floor_y) in rows.floor_y.iter().take(rows.len).enumerate() {
        if last_floor_y != Some(floor_y) {
            let y0 = |x: i32| n.permute(x.wrapping_add(floor_y));
            let y1 = |x: i32| n.permute(x.wrapping_add(floor_y).wrapping_add(1));
            let xy = [y0(x0), y0(x1), y1(x0), y1(x1)];
            for (i, hash) in corner.iter_mut().enumerate() {
                let z = column.floor_z.wrapping_add(i32::from(i >= 4));
                *hash = n.permute(xy[i % 4].wrapping_add(z));
            }
            last_floor_y = Some(floor_y);
        }
        for (to, from) in hashes.iter_mut().zip(corner) {
            to[row] = from;
        }
    }
}

/// Adds the rows of every column to `buffer`.
#[inline(always)]
pub(super) fn sample<S: Lookup>(simd: S, pass: &Pass, rows: &Rows, buffer: &mut [f32]) {
    let mut hashes = [[0; ROWS]; 8];
    for index in 0..pass.volume.size_x * pass.volume.size_z {
        let column = pass.column(index);
        let base = index * pass.volume.size_y + rows.start;
        if let Some(out) = buffer.get_mut(base..base + rows.len) {
            hash(pass, rows, &column, &mut hashes);
            blend(simd, pass, rows, (&column, &hashes), out);
        }
    }
}

/// Blends the rows of one column, a vector of rows at a time.
#[inline(always)]
fn blend<S: Lookup>(
    simd: S,
    pass: &Pass,
    rows: &Rows,
    (column, hashes): (&Column, &Hashes),
    out: &mut [f32],
) {
    let lanes = S::f32s::LEN;
    let tables = Tables::new(column);
    let alpha_x = S::f32s::splat(simd, column.alpha_x);
    let alpha_z = S::f32s::splat(simd, column.alpha_z);
    let amplitude = S::f32s::splat(simd, pass.amplitude);
    for (at, out) in out.chunks_mut(lanes).enumerate() {
        let first = at * lanes;
        // `ROWS` is a multiple of every vector width, so a whole vector is always there.
        let y = S::f32s::from_slice(simd, &rows.y[first..first + lanes]);
        let alpha_y = S::f32s::from_slice(simd, &rows.alpha[first..first + lanes]);
        let high = y - 1.0;
        let c = |i: usize, y: S::f32s| {
            let hash = &hashes[i][first..first + lanes];
            let dxz = &tables.dxz[(i & 1) + 2 * (i >> 2)];
            simd.lookup(dxz, hash) + simd.lookup(&tables.gy, hash) * y
        };
        let value = amplitude
            * lerp3(
                alpha_x,
                alpha_y,
                alpha_z,
                c(0, y),
                c(1, y),
                c(2, high),
                c(3, high),
                c(4, y),
                c(5, y),
                c(6, high),
                c(7, high),
            );
        if out.len() == lanes {
            (S::f32s::from_slice(simd, out) + value).store_slice(out);
        } else {
            let mut values = [0.0; ROWS];
            value.store_slice(&mut values[..lanes]);
            for (slot, value) in out.iter_mut().zip(values) {
                *slot += value;
            }
        }
    }
}
