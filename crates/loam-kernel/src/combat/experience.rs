//! Experience levels and what death drops.

/// The points from `level` to the next.
#[must_use]
pub fn points_for_next_level(level: u32) -> u32 {
    match level {
        30.. => (level - 30).saturating_mul(9).saturating_add(112),
        15..30 => 37 + (level - 15) * 5,
        _ => 7 + level * 2,
    }
}

/// The experience a dead player drops. Mobs drop what their type says.
#[must_use]
pub fn death_experience(level: u32, keep_inventory: bool, spectator: bool) -> u32 {
    if keep_inventory || spectator {
        0
    } else {
        level.saturating_mul(7).min(100)
    }
}

/// The values of the orbs that `amount` points drop as.
pub fn orb_values(mut amount: u32) -> impl Iterator<Item = u32> {
    const SIZES: [u32; 11] = [2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3, 1];
    std::iter::from_fn(move || {
        let size = SIZES.into_iter().find(|&s| s <= amount)?;
        amount -= size;
        Some(size)
    })
}

/// The experience bar of a player.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
