//! A player NPC as data: its name, skin, place and pose. [`Ctx::spawn_npc`](crate::Ctx)
//! spawns it.

use alloc::string::String;

use crate::Vec3;

/// Every skin layer: the cape, the jacket, the sleeves, the trouser legs and the hat.
pub const ALL_SKIN_PARTS: u8 = 0x7f;

/// A signed `textures` property of a game profile, as
/// `sessionserver.mojang.com/session/minecraft/profile/<id>?unsigned=false` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// The property value, in base64.
    pub value: String,
    /// Its signature, in base64. A client shows no skin without it.
    pub signature: String,
}

impl Skin {
    /// A skin as the host writes it: the value, a space and the signature.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (value, signature) = text.split_once(' ')?;
        Some(Self {
            value: value.into(),
            signature: signature.into(),
        })
    }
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
    /// Its skin. `None` gives a default skin.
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
