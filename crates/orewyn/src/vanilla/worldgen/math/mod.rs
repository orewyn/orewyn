//! Java's maths, bit for bit: `StrictMath` is fdlibm, so fdlibm's algorithms
//! give the same result on every machine. Floats stay `f32` where vanilla's do.

mod fdlibm_log;
mod fdlibm_sin;
mod interp;
pub(crate) mod java;
mod trig;

pub use fdlibm_log::log;
pub use fdlibm_sin::{cos as strict_cos, sin as strict_sin};
pub use interp::{floor, lerp3, pow2, smoothstep};
pub use trig::{cos, sin};

#[cfg(test)]
mod tests;
