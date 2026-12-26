//! What vanilla world data drives in a running world: the behaviour of block states, features
//! (`/place feature`, tree growth), jigsaw structures (`/place jigsaw`, jigsaw blocks), biome
//! temperatures and the random sources. Terrain comes from plugins, such as `fallow:world-gen`.
//!
//! Every number it computes must match the Java server bit for bit
//! ([parity](../../../docs/design/parity.md)), so the maths follows Java's
//! rules: wrapping integer arithmetic, no fused multiply-add, and fdlibm
//! functions where Java uses `StrictMath`.
#![allow(
    clippy::many_single_char_names,
    clippy::excessive_precision,
    clippy::float_cmp,
    reason = "Java narrows and widens numbers silently and compares floats exactly, and vanilla's \
              output depends on that, so these casts are the behaviour we copy. Ported routines \
              keep the names and constants of their Java or C source for a line by line comparison"
)]

pub(crate) mod biome;
pub(crate) mod carver;
pub(crate) mod data;
pub(crate) mod end;
pub mod features;
pub(crate) mod math;
pub(crate) mod noise;
pub mod random;
mod shared;
pub(crate) mod state;
pub(crate) mod structure;
