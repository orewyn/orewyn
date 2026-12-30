//! The fields of `world_border.dat`.

use super::{Border, MAX_CENTER};
use crate::world::Vec3;

/// The border as it is saved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSettings {
    /// The centre.
    pub center_x: f64,
    /// The centre.
    pub center_z: f64,
    /// Damage for each block beyond the safe zone.
    pub damage_per_block: f64,
    /// The safe distance outside.
    pub safe_zone: f64,
    /// The warning distance.
    pub warning_blocks: i32,
    /// The warning time.
    pub warning_time: i32,
    /// The width now.
    pub size: f64,
    /// Ticks left of a change, or 0.
    pub lerp_time: i64,
    /// The width that the change ends at.
    pub lerp_target: f64,
}

/// A saved border that vanilla would refuse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingsError {
    /// The centre that is out of range.
    pub center: Vec3,
}

impl core::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Vec3 { x, z, .. } = self.center;
        write!(f, "world border centre ({x}, {z}) is out of range")
    }
}

impl core::error::Error for SettingsError {}

impl Border {
    /// What to save.
    #[must_use]
    pub fn settings(&self) -> BorderSettings {
        BorderSettings {
            center_x: self.center_x,
            center_z: self.center_z,
            damage_per_block: self.damage_per_block,
            safe_zone: self.safe_zone,
            warning_blocks: self.warning_blocks,
            warning_time: self.warning_time,
            size: self.size,
            lerp_time: self.lerp_time(),
            lerp_target: self.lerp_target(),
        }
    }

    /// The border that was saved. A change under way goes on.
    ///
    /// # Errors
    ///
    /// Fails if the centre is out of range.
    pub fn from_settings(s: &BorderSettings) -> Result<Self, SettingsError> {
        let range = -MAX_CENTER..=MAX_CENTER;
        if !range.contains(&s.center_x) || !range.contains(&s.center_z) {
            return Err(SettingsError {
                center: Vec3::new(s.center_x, 0.0, s.center_z),
            });
        }
        let mut border = Self {
            center_x: s.center_x,
            center_z: s.center_z,
            damage_per_block: s.damage_per_block,
            safe_zone: s.safe_zone,
            warning_blocks: s.warning_blocks,
            warning_time: s.warning_time,
            ..Self::default()
        };
        if s.lerp_time > 0 {
            border.lerp_size(s.size, s.lerp_target, s.lerp_time);
        } else {
            border.set_size(s.size);
        }
        Ok(border)
    }
}
