//! The local difficulty of a place, as vanilla's `DifficultyInstance`.

/// The brightness of the moon on each of its eight nights.
const MOON: [f32; 8] = [1.0, 0.75, 0.5, 0.25, 0.0, 0.25, 0.5, 0.75];

/// The inhabited time from which a chunk adds no more: 150 days of 20 minutes.
const SETTLED: f32 = 3_600_000.0;

/// The local difficulty of a chunk. `difficulty` is 0 (peaceful) to 3 (hard), `day_time` counts
/// over all days, and `inhabited` is the ticks that players have stayed.
#[must_use]
#[expect(clippy::cast_precision_loss, reason = "vanilla computes in floats too")]
pub fn effective_difficulty(difficulty: u8, day_time: u64, inhabited: u64) -> f32 {
    if difficulty == 0 {
        return 0.0;
    }
    let global = ((day_time as f32 - 72_000.0) / 1_440_000.0).clamp(0.0, 1.0) * 0.25;
    let moon = usize::try_from(day_time / 24_000 % 8).ok();
    let moon = moon.and_then(|i| MOON.get(i)).copied().unwrap_or(0.0);
    let stayed = (inhabited as f32 / SETTLED).clamp(0.0, 1.0);
    let mut local = stayed * if difficulty == 3 { 1.0 } else { 0.75 };
    local += (moon * 0.25).clamp(0.0, global);
    if difficulty == 1 {
        local *= 0.5;
    }
    f32::from(difficulty) * (0.75 + global + local)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Difficulty, day time, inhabited time and local difficulty, as vanilla 26.4.1's
    /// `DifficultyInstance` answers with the moon of that day.
    const VANILLA: [(u8, u64, u64, f32); 18] = [
        (0, 9_000_000, 3_600_000, 0.0),
        (1, 0, 0, 0.75),
        (2, 0, 0, 1.5),
        (3, 0, 0, 2.25),
        (2, 0, 1_800_000, 2.25),
        (3, 0, 1_800_000, 3.75),
        (1, 0, 7_200_000, 1.125),
        (3, 0, 7_200_000, 5.25),
        (2, 72_000, 0, 1.5),
        (2, 792_000, 0, 2.0),
        (2, 1_512_000, 900_000, 2.75),
        (3, 1_920_000, 3_600_000, 6.75),
        (1, 1_920_000, 3_600_000, 1.5),
        (2, 1_944_000, 100_000, 2.416_666_7),
        (3, 2_000_000, 450_000, 3.5625),
        (2, 96_000, 2_700_000, 2.633_333_2),
        (3, 168_000, 1_234_567, 3.378_806),
        (2, 120_000, 0, 1.533_333_3),
    ];

    #[test]
    fn the_local_difficulty_is_vanillas_for_the_time_the_moon_and_the_time_stayed() {
        for (difficulty, day_time, inhabited, expected) in VANILLA {
            let got = effective_difficulty(difficulty, day_time, inhabited);
            assert!(
                (got - expected).abs() < 1e-6,
                "{difficulty} {day_time} {inhabited}: {got} for {expected}"
            );
        }
    }
}
