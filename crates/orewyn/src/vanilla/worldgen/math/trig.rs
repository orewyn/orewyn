//! `Mth.sin` and `Mth.cos`: a table of 65,536 floats, as vanilla uses them.

use crate::vanilla::worldgen::math::java;
use std::sync::OnceLock;

use super::fdlibm_sin;

/// The table's scale: `65536 / (2 pi)`.
const SCALE: f64 = 10_430.378_350_470_453;

fn table() -> &'static [f32] {
    static TABLE: OnceLock<Box<[f32]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = vec![0.0_f32; 65536].into_boxed_slice();
        for (i, entry) in table.iter_mut().enumerate() {
            *entry = java::d2f(fdlibm_sin::sin(f64::from(java::count(i)) / SCALE));
        }
        // Vanilla pins the four quadrant points exactly.
        table[0] = 0.0;
        table[16384] = 1.0;
        table[32768] = 0.0;
        table[49152] = -1.0;
        table
    })
}

/// `Mth.sin(i)`.
#[must_use]
pub fn sin(i: f64) -> f32 {
    let t = table();
    if i >= 0.0 {
        t[java::index(java::l2i(java::d2l(i * SCALE + 0.5) & 65535))]
    } else {
        -t[java::index(java::l2i(java::d2l(-i * SCALE + 0.5) & 65535))]
    }
}

/// `Mth.cos(i)`.
#[must_use]
pub fn cos(i: f64) -> f32 {
    let t = table();
    if i >= 0.0 {
        t[java::index(java::l2i(java::d2l(i * SCALE + 16384.0 + 0.5) & 65535))]
    } else {
        t[java::index(java::l2i(java::d2l(-i * SCALE + 16384.0 + 0.5) & 65535))]
    }
}
