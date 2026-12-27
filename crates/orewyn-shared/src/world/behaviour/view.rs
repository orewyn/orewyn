//! What a provider reads of the world.

use super::Pos;
use crate::world::game_rules::GameRules;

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

    /// The angle of the sun in degrees, 0 at noon. It is 0 where the dimension has no day. A view
    /// that wraps another passes it on.
    fn sun_angle(&self) -> f32 {
        0.0
    }

    /// Whether it rains or snows in the world.
    fn raining(&self) -> bool {
        false
    }

    /// The height of the first block above everything that blocks motion or holds a
    /// fluid in a column, or `None` outside the loaded world.
    fn motion_surface(&self, _x: i32, _z: i32) -> Option<i32> {
        None
    }

    /// Whether the time of day has eyeblossoms open. `None` is in a dimension with no day, where
    /// they stay as they are. A view that wraps another passes it on.
    fn eyeblossom_open(&self) -> Option<bool> {
        None
    }

    /// The biome ID at a position, or `None` outside the loaded world.
    fn biome(&self, _pos: Pos) -> Option<u32> {
        None
    }

    /// The dimension type of the world, such as `minecraft:the_end`.
    fn dimension_type(&self) -> &str {
        crate::world::DimensionType::OVERWORLD
    }

    /// Whether water boils away and lava flows fast and far, as in the Nether.
    // ponytail: the Nether's ID stands for the environment attributes `fast_lava` and
    // `water_evaporates`; read them once a custom dimension needs them.
    fn ultrawarm(&self) -> bool {
        self.dimension_type() == crate::world::DimensionType::THE_NETHER
    }

    /// The game rules of the world. A view that wraps another passes them on.
    fn game_rules(&self) -> GameRules {
        GameRules::default()
    }
}
