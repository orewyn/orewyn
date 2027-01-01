//! What the core runs of a mannequin, which no plugin's mind drives: the body of vanilla
//! 26.4.1's `Mannequin`. What it shows comes from its saved data, as for any entity.

use super::{Entity, camel, living_size};
use crate::model::{MetadataValue, Pose, stored_flag};

/// The index of the pose in the data of every entity.
const POSE: u8 = 6;
/// The index of the shown layers of the skin.
const LAYERS: u8 = 16;
/// Every layer, which vanilla gives a mannequin whose data hides none.
const ALL_LAYERS: i8 = 0x7f;

impl Entity {
    pub(crate) fn is_mannequin(&self) -> bool {
        self.kind.info().is_some_and(|k| k.name == "mannequin")
    }

    /// Gives a new mannequin what differs from the client's default.
    pub(crate) fn start_mannequin(&mut self) {
        if self.is_mannequin() {
            self.describe(vec![(LAYERS, MetadataValue::Byte(ALL_LAYERS))]);
        }
    }

    /// Its own maximum health, the one that every living entity of vanilla starts with.
    pub(super) fn mannequin_health(&self) -> Option<f32> {
        self.is_mannequin().then_some(20.0)
    }

    /// Whether `nbt` makes it a mannequin that nothing moves.
    pub(super) fn stands_fast(&self, nbt: &[u8]) -> bool {
        self.is_mannequin() && stored_flag(nbt, "immovable")
    }

    /// The width and height of a grown, living one; those of a mannequin follow its pose,
    /// as a player's do, and a camel is lower while it sits.
    pub(crate) fn posed_size(&self) -> Option<(f32, f32)> {
        let (width, height, _) = living_size(self.kind.info()?.name)?;
        if !self.is_mannequin() {
            let sitting = camel::sitting_size(self);
            return Some((width, sitting.map_or(height, |(height, _)| height)));
        }
        let pose = self.metadata.iter().find(|(i, _)| *i == POSE);
        Some(match pose {
            Some((_, MetadataValue::Pose(Pose::Crouching))) => (width, 1.5),
            Some((_, MetadataValue::Pose(Pose::Swimming | Pose::FallFlying))) => (width, 0.6),
            Some((_, MetadataValue::Pose(Pose::Sleeping))) => (0.2, 0.2),
            _ => (width, height),
        })
    }
}
