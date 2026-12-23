//! What a provider reads of the world.

use super::Pos;

/// What a provider reads of the world.
pub trait BlockView {
    /// The block state at a position, or `None` outside the loaded, buildable world.
    fn state(&self, pos: Pos) -> Option<u32>;

    /// The stored sky light and block light at a position, or `None` where neither is known.
    fn light(&self, _pos: Pos) -> Option<(u8, u8)> {
        None
    }

    /// How much the time of day darkens the sky light, 0 to 11.
    fn sky_darken(&self) -> u8 {
        0
    }

    /// The biome ID at a position, or `None` outside the loaded world.
    fn biome(&self, _pos: Pos) -> Option<u32> {
        None
    }

    /// Whether water boils away and lava flows fast and far, as in the Nether.
    fn ultrawarm(&self) -> bool {
        false
    }
}
