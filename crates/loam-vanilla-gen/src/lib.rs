//! `vanilla:overworld`, the vanilla overworld generator, native and Tier 1.
//!
//! Every number it computes must match the Java server bit for bit
//! ([parity](../../../docs/design/parity.md)), so the maths follows Java's
//! rules: wrapping integer arithmetic, no fused multiply-add, and fdlibm
//! functions where Java uses `StrictMath`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Java narrows and widens numbers silently, and vanilla's output depends on
// exactly that, so these casts are the behaviour we copy, not accidents.
// Ported routines keep the names and constants of their Java or C source so
// that a reader can compare them line by line. Java compares floats exactly,
// and so do these ports.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::excessive_precision,
    clippy::float_cmp
)]

pub mod biome;
pub mod carver;
pub mod data;
pub mod density;
pub mod end;
pub mod features;
pub mod math;
pub mod noise;
pub mod provider;
pub mod random;
pub mod spawn;
pub mod state;
pub mod terrain;
pub mod volume;
