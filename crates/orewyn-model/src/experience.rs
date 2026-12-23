//! The experience bar of a player, as vanilla counts it.

use serde::{Deserialize, Serialize};

/// The points from `level` to the next.
#[must_use]
pub fn points_for_next_level(level: u32) -> u32 {
    match level {
        30.. => (level - 30).saturating_mul(9).saturating_add(112),
        15..30 => 37 + (level - 15) * 5,
        _ => 7 + level * 2,
    }
}

/// The experience bar of a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Experience {
    /// The level.
    pub level: u32,
    /// The part of the next level, 0 to 1.
    pub progress: f32,
    /// All points ever collected.
    pub total: u32,
}

impl Experience {
    /// Collects points.
    pub fn give(&mut self, points: u32) {
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let needed = |level| points_for_next_level(level) as f32;
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let gained = points as f32;
        self.progress += gained / needed(self.level);
        self.total = self
            .total
            .saturating_add(points)
            .min(i32::MAX.unsigned_abs());
        // Bounded: a level holds at least 7 points.
        while self.progress >= 1.0 && self.level < u32::MAX {
            let over = (self.progress - 1.0) * needed(self.level);
            self.level += 1;
            self.progress = over / needed(self.level);
        }
    }
}
