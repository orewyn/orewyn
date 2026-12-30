//! The `kinetic_weapon` component: what an item that is held in use does to what it meets,
//! by the speed of both.

/// When a charge does one of its three things.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KineticCondition {
    /// The last tick after the delay at which it still does.
    pub max_ticks: u32,
    /// The least speed of the attacker along its look, in blocks a second.
    pub min_speed: f32,
    /// The least speed towards the target, in blocks a second.
    pub min_relative_speed: f32,
}

impl KineticCondition {
    /// Whether it holds `ticks` after the delay, at these speeds.
    #[must_use]
    pub fn holds(&self, ticks: u64, speed: f64, relative: f64) -> bool {
        ticks <= u64::from(self.max_ticks)
            && speed >= f64::from(self.min_speed)
            && relative >= f64::from(self.min_relative_speed)
    }
}

/// The component of a spear.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kinetic {
    /// The ticks of the use before it meets anything.
    pub delay: u32,
    /// The damage for each block a second towards the target.
    pub damage_multiplier: f32,
    /// When it throws a rider off.
    pub dismount: Option<KineticCondition>,
    /// When it knocks back.
    pub knockback: Option<KineticCondition>,
    /// When it hurts.
    pub damage: Option<KineticCondition>,
    /// The sound of raising it, without `minecraft:`.
    pub sound: Option<String>,
}
