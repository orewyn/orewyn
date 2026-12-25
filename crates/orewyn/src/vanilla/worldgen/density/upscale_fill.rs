//! `PolymorphicUpscaler.doUpscale`: interpolates a grid of cell samples into the output volume.

use super::upscale::Axis;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

use super::upscale::Plan;

struct Tables {
    x: Vec<[f32; 2]>,
    z: Vec<[f32; 2]>,
}

/// `Coefficients.multiply`.
fn mul(c: [f32; 2], linear: bool, s: &[f32], start: usize, stride: usize) -> f32 {
    if linear {
        c[0] * s[start] + c[1] * s[start + stride]
    } else {
        s[start]
    }
}

/// Fills `out` (laid out by `volume`) from the `cells` samples, following the plans.
// complexity: 33, from before the limit (#1446)
pub(super) fn upscale(
    plans: [Plan; 3],
    out: &mut [f32],
    volume: &Volume,
    cell_buffer: &[f32],
    cells: &Volume,
) {
    let [x, y, z] = plans;
    let counts = [
        x.sample_count_axis(),
        y.sample_count_axis(),
        z.sample_count_axis(),
    ];
    let (stride_y, stride_z, stride_x) = (1, counts[1], counts[2] * counts[1]);
    let tables = Tables {
        x: Axis::table(x.linear, x.cell_size),
        z: Axis::table(z.linear, z.cell_size),
    };
    let mut samples = vec![0.0_f32; counts[0] * counts[1] * counts[2]];
    let mut scratch_x = vec![0.0_f32; stride_x];
    let mut scratch_z = vec![0.0_f32; stride_z];
    let cell_index = |sx: usize, sy: usize, sz: usize| cells.index(sx, sy, sz);
    for cz in 0..z.cell_output_count {
        let out_z = z.min_cell_output + java::count(cz) * z.cell_size;
        for cx in 0..x.cell_output_count {
            let out_x = x.min_cell_output + java::count(cx) * x.cell_size;
            for ox in 0..counts[0] {
                let sx = (cx + ox).min(cells.size_x - 1);
                for oz in 0..counts[2] {
                    let sz = (cz + oz).min(cells.size_z - 1);
                    for oy in 0..counts[1] {
                        let sy = oy.min(cells.size_y - 1);
                        samples[ox * stride_x + oy * stride_y + oz * stride_z] =
                            cell_buffer[cell_index(sx, sy, sz)];
                    }
                }
            }
            let mut ctx = Fill {
                plans: [x, y, z],
                tables: &tables,
                strides: [stride_x, stride_y, stride_z],
                volume,
                out: &mut *out,
            };
            ctx.cell(
                out_x,
                y.min_cell_output,
                out_z,
                &samples,
                &mut scratch_x,
                &mut scratch_z,
            );
            for cy in 1..y.cell_output_count {
                let out_y = y.min_cell_output + java::count(cy) * y.cell_size;
                let last_oy = counts[1] - 1;
                let next_sy = (cy + last_oy).min(cells.size_y - 1);
                for ox in 0..counts[0] {
                    let sx = (cx + ox).min(cells.size_x - 1);
                    for oz in 0..counts[2] {
                        let sz = (cz + oz).min(cells.size_z - 1);
                        let column = ox * stride_x + oz * stride_z;
                        for oy in 1..counts[1] {
                            let i = column + oy * stride_y;
                            samples[i - stride_y] = samples[i];
                        }
                        samples[column + last_oy * stride_y] =
                            cell_buffer[cell_index(sx, next_sy, sz)];
                    }
                }
                let mut ctx = Fill {
                    plans: [x, y, z],
                    tables: &tables,
                    strides: [stride_x, stride_y, stride_z],
                    volume,
                    out: &mut *out,
                };
                ctx.cell(
                    out_x,
                    out_y,
                    out_z,
                    &samples,
                    &mut scratch_x,
                    &mut scratch_z,
                );
            }
        }
    }
}

struct Fill<'a> {
    plans: [Plan; 3],
    tables: &'a Tables,
    strides: [usize; 3],
    volume: &'a Volume,
    out: &'a mut [f32],
}

impl Fill<'_> {
    /// `fillCell`.
    fn cell(&mut self, ox: i32, oy: i32, oz: i32, samples: &[f32], sx: &mut [f32], sz: &mut [f32]) {
        let [px, py, pz] = self.plans;
        let v = self.volume;
        let lo = |p: Plan, o: i32| if p.cell_size == 1 { 0 } else { 0.max(-o) };
        let hi = |p: Plan, o: i32, size: usize| {
            if p.cell_size == 1 {
                0
            } else {
                p.cell_size.min(java::count(size) - o) - 1
            }
        };
        let (x0, y0, z0) = (lo(px, ox), lo(py, oy), lo(pz, oz));
        let (x1, y1, z1) = (
            hi(px, ox, v.size_x),
            hi(py, oy, v.size_y),
            hi(pz, oz, v.size_z),
        );
        let vol_stride_x = v.size_z * v.size_y;
        let vol_stride_z = v.size_y;
        let mut index = v.index(
            java::index(ox + x0),
            java::index(oy + y0),
            java::index(oz + z0),
        );
        for x in x0..=x1 {
            let c = self.tables.x[java::index(x)];
            for (i, slot) in sx.iter_mut().enumerate().take(self.strides[0]) {
                *slot = mul(c, px.linear, samples, i, self.strides[0]);
            }
            self.zy(sx, sz, (z0, z1, y0, y1), index, vol_stride_z);
            index += vol_stride_x;
        }
    }

    /// `fillCellZy`.
    fn zy(
        &mut self,
        samples: &[f32],
        sz: &mut [f32],
        range: (i32, i32, i32, i32),
        mut index: usize,
        stride_z: usize,
    ) {
        let [_, py, pz] = self.plans;
        let (z0, z1, y0, y1) = range;
        if pz.linear && !py.linear {
            let (v0, v1) = (samples[0], samples[1]);
            let step = (v1 - v0) * (1.0 / java::i2f(pz.cell_size));
            for z in z0..=z1 {
                sz[0] = v0 + step * java::i2f(z);
                self.y(sz, (y0, y1), index);
                index += stride_z;
            }
        } else {
            for z in z0..=z1 {
                let c = self.tables.z[java::index(z)];
                for (i, slot) in sz.iter_mut().enumerate().take(self.strides[2]) {
                    *slot = mul(c, pz.linear, samples, i, self.strides[2]);
                }
                self.y(sz, (y0, y1), index);
                index += stride_z;
            }
        }
    }

    /// `fillCellY`.
    fn y(&mut self, samples: &[f32], range: (i32, i32), mut index: usize) {
        let py = self.plans[1];
        let (y0, y1) = range;
        if py.linear {
            let (v0, v1) = (samples[0], samples[self.strides[1]]);
            let step = (v1 - v0) * (1.0 / java::i2f(py.cell_size));
            for y in y0..=y1 {
                self.out[index] = v0 + step * java::i2f(y);
                index += 1;
            }
        } else {
            for _ in y0..=y1 {
                self.out[index] = samples[0];
                index += 1;
            }
        }
    }
}
