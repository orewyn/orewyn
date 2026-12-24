//! The behaviour flags that `crates/orewyn/java/BlockReport.java` writes.

/// `isAir`.
pub const AIR: u64 = 1;
/// `canBeReplaced`.
pub const REPLACEABLE: u64 = 1 << 1;
/// `isSolid` (the legacy flag).
pub const SOLID: u64 = 1 << 2;
/// `liquid` (the legacy flag).
pub const LIQUID: u64 = 1 << 3;
/// `canOcclude`.
pub const OCCLUDES: u64 = 1 << 5;
/// `isSolidRender`.
pub const SOLID_RENDER: u64 = 1 << 6;
/// `isCollisionShapeFullBlock`.
pub const FULL_COLLISION: u64 = 1 << 7;
/// The collision shape is empty.
pub const NO_COLLISION: u64 = 1 << 8;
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
/// First of six bits: the face supports the centre (`SupportType.CENTER`).
pub const CENTER_SHIFT: u32 = 23;
/// First of six bits: the face supports the rim (`SupportType.RIGID`).
pub const RIGID_SHIFT: u32 = 29;
/// Carries redstone power through itself (`isRedstoneConductor`).
pub const CONDUCTOR: u64 = 1 << 35;
/// First of five bits: vanilla's ordinal of the instrument that a note block takes from it.
pub const INSTRUMENT_SHIFT: u32 = 36;
