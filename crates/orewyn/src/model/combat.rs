//! What the kernel tells clients about a fight.

/// How an entity was hurt, as a client shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hurt {
    /// The damage type, such as `minecraft:player_attack`.
    pub kind: String,
    /// Who did it, by its stable kernel ID.
    pub attacker: Option<u64>,
    /// A critical hit, of the magic kind when true.
    pub critical: Option<bool>,
}

/// What a fight does to a client's own entity.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CombatCommand {
    /// Its health, on each change.
    Health(f32),
    /// The air it has left, in ticks: the bubbles.
    Air(i32),
    /// The ticks of cold it took up: the frost.
    Frozen(i32),
    /// Its velocity: knockback.
    Velocity([f64; 3]),
    /// It was hurt: the red flash, sound and tilt.
    Hurt {
        /// Who and how.
        hurt: Hurt,
        /// The direction of the tilt in degrees, relative to where it looks.
        yaw: f32,
    },
}
