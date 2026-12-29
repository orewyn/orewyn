/// What the kernel needs to know about a block state.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of a block state"
)]
pub struct Traits {
    /// Vanilla's destroy speed. It is negative for a block that cannot be broken.
    pub hardness: f32,
    /// Whether vanilla needs the right tool to harvest it, which makes the empty hand slower.
    pub needs_tool: bool,
    /// Whether it fills its whole block, so a player cannot stand in it.
    pub full_cube: bool,
    /// Blocks motion, for the ocean floor heightmap.
    pub blocks_motion: bool,
    /// Holds a fluid.
    pub fluid: bool,
    /// Is leaves.
    pub leaves: bool,
    /// Another block can be placed into it, as into air or tall grass.
    pub replaceable: bool,
    /// Is one of vanilla's redstone conductors, which hold the lid of a chest below shut.
    pub conductor: bool,
}
