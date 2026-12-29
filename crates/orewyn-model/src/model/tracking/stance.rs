//! The entity data that shows a player's stance.

use super::Stance;
use crate::model::entity::{Metadata, MetadataValue, Pose};
use crate::model::interaction::Hand;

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
