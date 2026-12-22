//! The vanilla generators `vanilla:overworld`, `vanilla:nether` and `vanilla:end`, native and Tier 1. What
//! differs between dimensions is a [`stem::Stem`]; the rest comes from the vanilla data.
//!
//! Every number it computes must match the Java server bit for bit
//! ([parity](../../../docs/design/parity.md)), so the maths follows Java's
//! rules: wrapping integer arithmetic, no fused multiply-add, and fdlibm
//! functions where Java uses `StrictMath`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::excessive_precision,
    clippy::float_cmp,
    reason = "Java narrows and widens numbers silently and compares floats exactly, and vanilla's \
              output depends on that, so these casts are the behaviour we copy. Ported routines \
              keep the names and constants of their Java or C source for a line by line comparison"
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
mod shared;
pub mod spawn;
pub mod state;
pub mod stem;
pub mod structure;
pub mod terrain;
pub mod volume;
