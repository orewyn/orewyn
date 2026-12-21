//! The surface step: `MaterialSystem` (surface depth, clay bands) and `SurfaceExtensions`
//! (eroded badlands pillars, frozen ocean icebergs).

mod extensions;
mod system;

#[cfg(test)]
mod tests;

pub use extensions::{BlockColumn, SurfaceExtensions};
pub use system::MaterialSystem;
