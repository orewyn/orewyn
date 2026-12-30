//! fdlibm's `sin`, the algorithm behind `StrictMath.sin`, for arguments below about 12.
//!
//! Vanilla's sine table holds `Math.sin` values. A `HotSpot` intrinsic computes those, and it
//! agrees with fdlibm to the last bit of the double for these arguments in practice; the table test
//! compares every entry with the vanilla server.
//
// The algorithm and constants are from fdlibm, under this notice:
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Developed at SunPro, a Sun Microsystems, Inc. business. Permission to use,
// copy, modify, and distribute this software is freely granted, provided that
// this notice is preserved.
use crate::vanilla::worldgen::math::java;

// ponytail: only the medium-size argument reduction of `__ieee754_rem_pio2` (the first
// four multiples of pi/2 are enough for the table's range). Upgrade path: the large
// argument branch if another caller needs arguments beyond 12.

const S1: f64 = -1.666_666_666_666_663_243_48e-01;
const S2: f64 = 8.333_333_333_322_489_461_24e-03;
const S3: f64 = -1.984_126_982_985_794_931_34e-04;
const S4: f64 = 2.755_731_370_707_006_767_89e-06;
const S5: f64 = -2.505_076_025_340_686_341_95e-08;
const S6: f64 = 1.589_690_995_211_550_102_21e-10;
const C1: f64 = 4.166_666_666_666_660_190_37e-02;
const C2: f64 = -1.388_888_888_887_410_957_49e-03;
const C3: f64 = 2.480_158_728_947_672_941_78e-05;
const C4: f64 = -2.755_731_435_139_066_330_35e-07;
const C5: f64 = 2.087_572_321_298_174_827_90e-09;
const C6: f64 = -1.135_964_755_778_819_482_65e-11;

const INVPIO2: f64 = std::f64::consts::FRAC_2_PI;
const PIO2_1: f64 = 1.570_796_326_734_125_614_17e+00;
const PIO2_1T: f64 = 6.077_100_506_506_192_249_32e-11;
const PIO2_2: f64 = 6.077_100_506_303_965_976_60e-11;
const PIO2_2T: f64 = 2.022_266_248_795_950_631_54e-21;
const PIO2_3: f64 = 2.022_266_248_711_166_455_80e-21;
const PIO2_3T: f64 = 8.478_427_660_368_899_569_97e-32;

/// The high words of `n * pi / 2` for `n = 1..=8`.
const NPIO2_HW: [i32; 8] = [
    0x3FF9_21FB,
    0x4009_21FB,
    0x4012_D97C,
    0x4019_21FB,
    0x401F_6A7A,
    0x4022_D97C,
    0x4025_FDBB,
    0x4029_21FB,
];

fn high(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

fn from_high(x: f64, high: i32) -> f64 {
    f64::from_bits((u64::from(high.cast_unsigned()) << 32) | (x.to_bits() & 0xFFFF_FFFF))
}

fn k_sin(x: f64, y: f64, iy: i32) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix < 0x3E40_0000 && java::d2i(x) == 0 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if iy == 0 {
        x + v * (S1 + z * r)
    } else {
        x - ((z * (0.5 * y - v * r) - y) - v * S1)
    }
}

fn k_cos(x: f64, y: f64) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix < 0x3E40_0000 && java::d2i(x) == 0 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3FD3_3333 {
        1.0 - (0.5 * z - (z * r - x * y))
    } else {
        let qx = if ix > 0x3FE9_0000 {
            0.28125
        } else {
            from_high(0.0, ix - 0x0020_0000)
        };
        let hz = 0.5 * z - qx;
        let a = 1.0 - qx;
        a - (hz - (z * r - x * y))
    }
}

/// The part of `__ieee754_rem_pio2` for `|x|` below `3 * pi / 4`: one `pi / 2` off.
fn rem_one_pio2(x: f64, hx: i32, ix: i32) -> (i32, f64, f64) {
    let sign = if hx > 0 { 1.0 } else { -1.0 };
    let mut z = x - sign * PIO2_1;
    let (y0, y1);
    if ix == 0x3FF9_21FB {
        z -= sign * PIO2_2;
        y0 = z - sign * PIO2_2T;
        y1 = (z - y0) - sign * PIO2_2T;
    } else {
        y0 = z - sign * PIO2_1T;
        y1 = (z - y0) - sign * PIO2_1T;
    }
    (if hx > 0 { 1 } else { -1 }, y0, y1)
}

/// `__ieee754_rem_pio2` for `|x|` up to 12: the quadrant and the remainder as two doubles.
fn rem_pio2(x: f64) -> (i32, f64, f64) {
    let hx = high(x);
    let ix = hx & 0x7FFF_FFFF;
    if ix <= 0x3FE9_21FB {
        return (0, x, 0.0);
    }
    if ix < 0x4002_D97C {
        return rem_one_pio2(x, hx, ix);
    }
    let t = x.abs();
    let n = java::d2i(t * INVPIO2 + 0.5);
    let fnn = f64::from(n);
    let mut r = t - fnn * PIO2_1;
    let mut w = fnn * PIO2_1T;
    let y0 = if n < 9 && ix != NPIO2_HW[java::index(n - 1)] {
        r - w
    } else {
        let j = ix >> 20;
        let mut y = r - w;
        let i = j - ((high(y) >> 20) & 0x7FF);
        if i > 16 {
            let t = r;
            w = fnn * PIO2_2;
            r = t - w;
            w = fnn * PIO2_2T - ((t - r) - w);
            y = r - w;
            let i = j - ((high(y) >> 20) & 0x7FF);
            if i > 49 {
                let t = r;
                w = fnn * PIO2_3;
                r = t - w;
                w = fnn * PIO2_3T - ((t - r) - w);
                y = r - w;
            }
        }
        y
    };
    let y1 = (r - y0) - w;
    if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) }
}

/// `StrictMath.sin(x)` for `|x|` up to 12.
#[must_use]
pub fn sin(x: f64) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix <= 0x3FE9_21FB {
        return k_sin(x, 0.0, 0);
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_sin(y0, y1, 1),
        1 => k_cos(y0, y1),
        2 => -k_sin(y0, y1, 1),
        _ => -k_cos(y0, y1),
    }
}

/// `StrictMath.cos(x)` for `|x|` up to 12.
#[must_use]
pub fn cos(x: f64) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix <= 0x3FE9_21FB {
        return k_cos(x, 0.0);
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_cos(y0, y1),
        1 => -k_sin(y0, y1, 1),
        2 => -k_cos(y0, y1),
        _ => k_sin(y0, y1, 1),
    }
}
