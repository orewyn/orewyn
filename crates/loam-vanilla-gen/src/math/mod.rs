//! Java's maths, bit for bit: `StrictMath` is fdlibm, so a port of fdlibm
//! gives the same result on every machine. Floats stay `f32` where vanilla's do.

mod fdlibm_log;
mod interp;

pub use fdlibm_log::log;
pub use interp::{floor, lerp, lerp2, lerp3, pow2, smoothstep};

#[cfg(test)]
mod tests;
