//! The batch path of Perlin and smeared Perlin noise over a volume.
//!
//! Vanilla computes the Y part of each corner dot product apart from the XZ part, and
//! reuses the XZ part while the lattice Y stays the same, so the sums round differently
//! from the single point path. This code keeps that order.

use super::gradient::GradientNoise;
use crate::worldgen::math::{floor, lerp3, smoothstep};
use crate::worldgen::volume::Volume;

/// `computeFudgeY`: the Y offset that smearing subtracts.
pub(super) fn compute_fudge_y(original_y: f64, relative_y: f64, fudge_y_scale: f64) -> f64 {
    let limit = if original_y >= 0.0 && original_y < relative_y {
        original_y
    } else {
        relative_y
    };
    f64::from(floor(limit / fudge_y_scale + f64::from(1.0e-7_f32))) * fudge_y_scale
}

/// The XZ dot products and Y gradient components of the eight corners of a cell.
#[derive(Default)]
struct Corners {
    dxz: [f32; 8],
    gy: [f32; 8],
}

impl Corners {
    /// Loads the corners for lattice cell `(x0, x1)` at `floor_y`, `floor_z`.
    fn load(
        &mut self,
        n: &GradientNoise,
        lattice: (i32, i32),
        floor_y: i32,
        floor_z: i32,
        rx: f32,
        rz: f32,
    ) {
        let (x0, x1) = lattice;
        let xy00 = n.permute(x0.wrapping_add(floor_y));
        let xy01 = n.permute(x0.wrapping_add(floor_y).wrapping_add(1));
        let xy10 = n.permute(x1.wrapping_add(floor_y));
        let xy11 = n.permute(x1.wrapping_add(floor_y).wrapping_add(1));
        // Corner order: 000, 100, 010, 110, 001, 101, 011, 111.
        let corners = [
            (xy00, 0, rx, rz),
            (xy10, 0, rx - 1.0, rz),
            (xy01, 0, rx, rz),
            (xy11, 0, rx - 1.0, rz),
            (xy00, 1, rx, rz - 1.0),
            (xy10, 1, rx - 1.0, rz - 1.0),
            (xy01, 1, rx, rz - 1.0),
            (xy11, 1, rx - 1.0, rz - 1.0),
        ];
        for (i, (xy, dz, fx, fz)) in corners.into_iter().enumerate() {
            let g = n.permute_to_grad(xy.wrapping_add(floor_z).wrapping_add(dz));
            self.dxz[i] = f32::from(g[0]) * fx + f32::from(g[2]) * fz;
            self.gy[i] = f32::from(g[1]);
        }
    }

    /// The blend of the corners at the given alphas and Y.
    fn blend(&self, alpha: (f32, f32, f32), y: f32) -> f32 {
        let c = |i: usize, dy: f32| self.dxz[i] + self.gy[i] * dy;
        lerp3(
            alpha.0,
            alpha.1,
            alpha.2,
            c(0, y),
            c(1, y),
            c(2, y - 1.0),
            c(3, y - 1.0),
            c(4, y),
            c(5, y),
            c(6, y - 1.0),
            c(7, y - 1.0),
        )
    }
}

/// `PerlinNoise.addToVolume` and, with `fudge_y_scale`, `SmearedPerlinNoise.addToVolume`.
pub(super) fn sample_volume(
    n: &GradientNoise,
    fudge_y_scale: Option<f64>,
    buffer: &mut [f32],
    volume: &Volume,
    xz_scale: f64,
    y_scale: f64,
    amplitude: f32,
) {
    let mut corners = Corners::default();
    let mut index = 0;
    for ix in 0..volume.size_x {
        let x = GradientNoise::wrap(f64::from(volume.block_x(ix)) * xz_scale) + n.offset[0];
        let floor_x = floor(x);
        let rx = (x - f64::from(floor_x)) as f32;
        let lattice = (n.permute(floor_x), n.permute(floor_x.wrapping_add(1)));
        let alpha_x = smoothstep(rx);
        for iz in 0..volume.size_z {
            let z = GradientNoise::wrap(f64::from(volume.block_z(iz)) * xz_scale) + n.offset[2];
            let floor_z = floor(z);
            let rz = (z - f64::from(floor_z)) as f32;
            let alpha_z = smoothstep(rz);
            let mut last_floor_y = i32::MIN;
            for iy in 0..volume.size_y {
                let original_y = f64::from(volume.block_y(iy)) * y_scale;
                let y = GradientNoise::wrap(original_y) + n.offset[1];
                let floor_y = floor(y);
                let ry = y - f64::from(floor_y);
                let alpha_y = smoothstep(ry as f32);
                if last_floor_y != floor_y {
                    corners.load(n, lattice, floor_y, floor_z, rx, rz);
                    last_floor_y = floor_y;
                }
                let fudge = fudge_y_scale.map_or(0.0, |s| compute_fudge_y(original_y, ry, s));
                let value =
                    amplitude * corners.blend((alpha_x, alpha_y, alpha_z), (ry - fudge) as f32);
                if let Some(slot) = buffer.get_mut(index) {
                    *slot += value;
                }
                index += 1;
            }
        }
    }
}
