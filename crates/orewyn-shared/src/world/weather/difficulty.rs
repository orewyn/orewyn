//! The regional difficulty that decides how often a strike brings a skeleton trap, as
//! vanilla's `DifficultyInstance`.

/// The brightness of the moon on each of its eight nights.
const MOON: [f32; 8] = [1.0, 0.75, 0.5, 0.25, 0.0, 0.25, 0.5, 0.75];

/// The effective difficulty of a difficulty by number (0 is peaceful, 3 hard) at a time of
/// day over all days.
///
/// `ponytail:` the time that players spent in the chunk counts as none, as it is not kept.
/// Upgrade path: the inhabited time of chunks.
#[must_use]
#[expect(clippy::cast_precision_loss, reason = "vanilla computes in floats too")]
pub fn effective_difficulty(difficulty: u8, day_time: u64) -> f32 {
    if difficulty == 0 {
        return 0.0;
    }
    let global = ((day_time as f32 - 72_000.0) / 1_440_000.0).clamp(0.0, 1.0) * 0.25;
    let moon = usize::try_from(day_time / 24_000 % 8).ok();
    let moon = moon.and_then(|i| MOON.get(i)).copied().unwrap_or(0.0);
    let mut local = (moon * 0.25).clamp(0.0, global);
    if difficulty == 1 {
        local *= 0.5;
    }
    f32::from(difficulty) * (0.75 + global + local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_difficulty_grows_with_the_days() {
        assert!(effective_difficulty(0, 9_000_000).abs() < f32::EPSILON);
        assert!((effective_difficulty(2, 0) - 1.5).abs() < f32::EPSILON);
        // Past the last day that counts, on the night of the full moon.
        assert!((effective_difficulty(3, 24_000 * 80) - 3.0 * 1.25).abs() < f32::EPSILON);
    }
}
