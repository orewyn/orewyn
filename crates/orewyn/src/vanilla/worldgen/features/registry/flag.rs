//! The behaviour flags that `crates/orewyn/java/BlockReport.java` writes.

/// Air.
pub const AIR: u64 = 1;
/// May be replaced.
pub const REPLACEABLE: u64 = 1 << 1;
/// Solid (the legacy flag).
pub const SOLID: u64 = 1 << 2;
/// `liquid` (the legacy flag).
pub const LIQUID: u64 = 1 << 3;
/// Solid to the renderer.
pub const SOLID_RENDER: u64 = 1 << 6;
/// The collision shape is a full block.
pub const FULL_COLLISION: u64 = 1 << 7;

/// The fluid state is a source.
pub const FLUID_SOURCE: u64 = 1 << 9;
/// The fluid state is not empty.
pub const FLUID: u64 = 1 << 10;
/// The fluid is falling.
pub const FLUID_FALLING: u64 = 1 << 11;
/// First of six bits: the face is sturdy (down, up, north, south, west, east).
pub const STURDY_SHIFT: u32 = 12;
/// Shift of the fluid amount (4 bits).
pub const AMOUNT_SHIFT: u32 = 18;
/// The fluid is lava.
pub const LAVA: u64 = 1 << 22;
/// First of six bits: the face supports the centre.
pub const CENTER_SHIFT: u32 = 23;
/// First of six bits: the face supports the rim.
pub const RIGID_SHIFT: u32 = 29;
/// Carries redstone power through itself.
pub const CONDUCTOR: u64 = 1 << 35;
/// First of five bits: vanilla's ordinal of the instrument that a note block takes from it.
pub const INSTRUMENT_SHIFT: u32 = 36;
