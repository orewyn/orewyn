//! The food of a player, and the exhaustion that vanilla charges for what a player does. A
//! plugin decides what exhaustion costs, and who feeds, heals or starves.

/// The movement that costs food. Walking, crouching, climbing, flying and
/// sprinting in the air cost nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    /// In the swimming pose.
    Swimming,
    /// Not swimming, the eyes under water.
    Submerged,
    /// In water, the eyes above it.
    Wading,
    /// Sprinting on the ground.
    Sprinting,
}

/// The food of a player, as it is saved and shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoodData {
    /// Food points, 0 to 20.
    pub food: u32,
    /// Saturation, never above the food points.
    pub saturation: f32,
    /// Vanilla's exhaustion, kept as it was read.
    pub exhaustion: f32,
    /// Vanilla's timer of the next heal or starvation, kept as it was read.
    pub timer: u32,
}

impl Default for FoodData {
    fn default() -> Self {
        Self {
            food: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            timer: 0,
        }
    }
}

/// Exhaustion for jumping.
#[must_use]
pub fn jump_exhaustion(sprinting: bool) -> f32 {
    if sprinting { 0.2 } else { 0.05 }
}

/// Exhaustion for one movement of `[x, y, z]` blocks, counted in whole
/// centimetres as vanilla's movement statistics do. A passenger is not
/// counted.
#[must_use]
pub fn travel_exhaustion(travel: Travel, [x, y, z]: [f64; 3]) -> f32 {
    let squared = match travel {
        Travel::Swimming | Travel::Submerged => x * x + y * y + z * z,
        Travel::Wading | Travel::Sprinting => x * x + z * z,
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java: Math.round((float) sqrt * 100), never negative"
    )]
    let centimetres = (squared.sqrt() as f32 * 100.0).round() as u16;
    let per_metre = match travel {
        Travel::Sprinting => 0.1,
        _ => 0.01,
    };
    per_metre * f32::from(centimetres) * 0.01
}
