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
    /// The seed of what an enchanting table offers; 0 before the first table.
    pub enchantment_seed: i32,
}

impl Experience {
    /// Pays `levels` for an enchantment, keeping the part of the next level. A bar
    /// that has fewer is emptied.
    pub fn pay_levels(&mut self, levels: u32) {
        if let Some(left) = self.level.checked_sub(levels) {
            self.level = left;
        } else {
            self.level = 0;
            self.progress = 0.0;
            self.total = 0;
        }
    }

    /// Gains whole levels, up to the most that the client can be told.
    pub fn add_levels(&mut self, levels: u32) {
        let level = self.level.saturating_add(levels);
        self.level = level.min(i32::MAX.unsigned_abs());
    }

    /// Loses points, as in vanilla.
    pub fn take(&mut self, points: u32) {
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let needed = |level| points_for_next_level(level) as f32;
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let lost = points as f32;
        self.progress -= lost / needed(self.level);
        self.total = self.total.saturating_sub(points);
        // Bounded: each step takes a level or ends at level 0.
        while self.progress < 0.0 {
            let short = self.progress * needed(self.level);
            if self.level == 0 {
                self.progress = 0.0;
                break;
            }
            self.level -= 1;
            self.progress = 1.0 + short / needed(self.level);
        }
    }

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
