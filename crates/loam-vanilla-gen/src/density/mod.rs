//! Density functions: a JSON tree of operators that turns a block position into a number.
//!
//! This follows the 26.4.1 compiler: each function becomes a [`Sampler`]. Only the point
//! path is ported so far (`sample_value`); the volume path comes with the chunk filling.
//! Vanilla's optimisations that depend on value ranges (such as dropping a `clamp` that
//! cannot clamp) give the same values, so they are left out.

mod compile;
mod gradient;
mod java_float;
mod sampler;
mod spline;

#[cfg(test)]
mod tests;

pub use compile::compile;
pub use sampler::Sampler;
