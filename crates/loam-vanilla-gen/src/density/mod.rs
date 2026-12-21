//! Density functions: a JSON tree of operators that turns a block position into a number.
//!
//! This follows the 26.4.1 compiler: each function becomes a [`Sampler`] with a point path
//! (`sample_value`) and a volume path (`sample_volume`).
//! Vanilla's optimisations that depend on value ranges (such as dropping a `clamp` that
//! cannot clamp) give the same values, so they are left out.

mod compile;
mod compile_more;
mod end;
mod eval_volume;
mod gradient;
mod java_float;
mod misc;
mod sampler;
mod spline;
mod upscale;
mod upscale_fill;

#[cfg(test)]
mod terrain_tests;
#[cfg(test)]
mod tests;

pub use compile::compile;
pub use sampler::Sampler;
