//! A player NPC as data: its name, skin, place and pose. `ctx.spawn_npc` of
//! the SDK spawns it.
//!
//! ```
//! use orewyn_kit::geom::Vec3;
//! use orewyn_kit::npc::Npc;
//!
//! let guide = Npc::new("Guide", Vec3::new(0.5, 64.0, 0.5))
//!     .looking_at(Vec3::new(0.5, 65.62, 8.5));
//! assert!(guide.yaw.abs() < 1e-9 && guide.pitch.abs() < 1e-9);
//! ```

use alloc::string::String;

use crate::geom::Vec3;

/// Every skin layer: the cape, the jacket, the sleeves, the trouser legs and the hat.
pub const ALL_SKIN_PARTS: u8 = 0x7f;

/// The height of the eyes of a standing player above its feet.
pub const EYE_HEIGHT: f64 = 1.62;

/// A signed `textures` property of a game profile, as
/// `sessionserver.mojang.com/session/minecraft/profile/<id>?unsigned=false` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// The property value, in base64.
    pub value: String,
    /// Its signature, in base64. A client shows no skin without it.
    pub signature: String,
}

/// A player NPC. The host checks the values when it spawns.
#[derive(Debug, Clone, PartialEq)]
pub struct Npc {
    /// The name above its head, 1 to 16 characters.
    pub name: String,
    /// Where its feet are.
    pub position: Vec3,
    /// Degrees: 0 faces south (+z), 90 faces west (-x).
    pub yaw: f64,
    /// Degrees: -90 looks up, 90 down.
    pub pitch: f64,
    /// Its skin; `None` gives a default skin.
    pub skin: Option<Skin>,
    /// The bits of the visible skin layers.
    pub skin_parts: u8,
    /// Whether it sneaks.
    pub sneaking: bool,
}

impl Npc {
    /// An NPC that stands at `position`, faces south and shows every layer of a default skin.
    #[must_use]
    pub fn new(name: &str, position: Vec3) -> Self {
        Self {
            name: name.into(),
            position,
            yaw: 0.0,
            pitch: 0.0,
            skin: None,
            skin_parts: ALL_SKIN_PARTS,
            sneaking: false,
        }
    }

    /// Turns it.
    #[must_use]
    pub const fn facing(mut self, yaw: f64, pitch: f64) -> Self {
        self.yaw = yaw;
        self.pitch = pitch;
        self
    }

    /// Turns it to look from its eyes at a point, such as a player's eyes.
    #[must_use]
    pub fn looking_at(self, target: Vec3) -> Self {
        let d = target - self.position - Vec3::new(0.0, EYE_HEIGHT, 0.0);
        let flat = libm::sqrt(d.x * d.x + d.z * d.z);
        // Adding 0.0 makes a negative zero positive.
        let yaw = libm::atan2(-d.x, d.z).to_degrees() + 0.0;
        let pitch = -libm::atan2(d.y, flat).to_degrees() + 0.0;
        self.facing(yaw, pitch)
    }

    /// Gives it a skin.
    #[must_use]
    pub fn skin(mut self, value: &str, signature: &str) -> Self {
        self.skin = Some(Skin {
            value: value.into(),
            signature: signature.into(),
        });
        self
    }

    /// Chooses the visible skin layers.
    #[must_use]
    pub const fn skin_parts(mut self, bits: u8) -> Self {
        self.skin_parts = bits;
        self
    }

    /// Makes it sneak.
    #[must_use]
    pub const fn sneaking(mut self, on: bool) -> Self {
        self.sneaking = on;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_at_a_point_as_a_player_does() {
        let npc = Npc::new("a", Vec3::new(0.0, 0.0, 0.0));
        // West of it, one block below its eyes and one block away.
        let n = npc.looking_at(Vec3::new(-1.0, EYE_HEIGHT - 1.0, 0.0));
        assert!((n.yaw - 90.0).abs() < 1e-9 && (n.pitch - 45.0).abs() < 1e-9);
    }
}
