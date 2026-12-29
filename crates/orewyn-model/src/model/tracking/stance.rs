//! What a player does with its body, and how others see it.

use crate::model::entity::{Metadata, MetadataValue, Pose};
use crate::model::interaction::Hand;

/// What a player is doing with its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent bits of the client's state"
)]
pub struct Stance {
    /// Holds the sneak key.
    pub sneaking: bool,
    /// Sprints.
    pub sprinting: bool,
    /// Sprints in water.
    pub swimming: bool,
    /// Glides with an elytra.
    pub gliding: bool,
    /// The hand that uses an item: eats, drinks, draws, blocks and the like.
    #[serde(default)]
    pub hand: Option<Hand>,
    /// Shows flames.
    #[serde(default)]
    pub burning: bool,
    /// The head of the bed that the player lies in.
    #[serde(default)]
    pub sleeping: Option<[i32; 3]>,
    /// What status effects show on it.
    #[serde(default)]
    pub effects: EffectLook,
    /// Spins along, as with a Riptide trident.
    #[serde(default)]
    pub spinning: bool,
    /// Lies flat under blocks too low to sneak under.
    #[serde(default)]
    pub crawling: bool,
    /// The variants of the parrots on the left and the right shoulder.
    #[serde(default)]
    pub shoulders: [Option<u32>; 2],
}

/// What others see of the status effects of an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct EffectLook {
    /// The effects that show particles, as [`crate::model::Effect::bit`]s.
    pub particles: u64,
    /// Those of them that are ambient, whose particles are fainter.
    pub faint: u64,
    /// Every active effect is ambient.
    pub ambient: bool,
    /// Invisibility.
    pub invisible: bool,
    /// Glowing.
    pub glowing: bool,
}

/// The index of a living entity's flags in its data, and the flag of a spin.
const LIVING_FLAGS: u8 = 8;
const SPINNING: i8 = 4;
const HAND_ACTIVE: i8 = 1;
const OFF_HAND_ACTIVE: i8 = 2;
/// The index of a living entity's sleeping position in its data.
const SLEEPING_POS: u8 = 14;
/// The indices of the parrots on a player's left and right shoulder.
const SHOULDERS: [u8; 2] = [19, 20];

impl Stance {
    /// Whether the body is the low one, 0.6 high: gliding, swimming, spinning or crawling.
    #[must_use]
    pub fn is_flat(self) -> bool {
        self.gliding || self.swimming || self.spinning || self.crawling
    }

    /// The entity data that shows the stance: the shared flags and the pose.
    #[must_use]
    pub fn metadata(self) -> Vec<Metadata> {
        let flags = i8::from(self.burning)
            | i8::from(self.sneaking) << 1
            | i8::from(self.sprinting) << 3
            | i8::from(self.swimming) << 4
            | i8::from(self.effects.invisible) << 5
            | i8::from(self.effects.glowing) << 6
            | if self.gliding { i8::MIN } else { 0 };
        let pose = if self.sleeping.is_some() {
            Pose::Sleeping
        } else if self.gliding {
            Pose::FallFlying
        } else if self.swimming {
            Pose::Swimming
        } else if self.spinning {
            Pose::SpinAttack
        } else if self.crawling {
            // Vanilla shows a crawl as swimming out of water.
            Pose::Swimming
        } else if self.sneaking {
            Pose::Crouching
        } else {
            Pose::Standing
        };
        let hand = match self.hand {
            Some(Hand::Main) => HAND_ACTIVE,
            Some(Hand::Off) => HAND_ACTIVE | OFF_HAND_ACTIVE,
            None => 0,
        };
        let spin = if self.spinning { SPINNING } else { 0 };
        let shoulders = SHOULDERS.into_iter().zip(self.shoulders);
        let mut values = vec![
            (0, MetadataValue::Byte(flags)),
            (6, MetadataValue::Pose(pose)),
            (LIVING_FLAGS, MetadataValue::Byte(hand | spin)),
            (
                10,
                MetadataValue::EffectParticles {
                    shown: self.effects.particles,
                    faint: self.effects.faint,
                },
            ),
            (11, MetadataValue::Bool(self.effects.ambient)),
            (SLEEPING_POS, MetadataValue::OptionalPos(self.sleeping)),
        ];
        values.extend(shoulders.map(|(i, v)| (i, MetadataValue::OptionalNumber(v))));
        values
    }
}
