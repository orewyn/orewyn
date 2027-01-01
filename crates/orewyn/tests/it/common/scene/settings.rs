//! The settings of a world.

use super::Stage;

fn set(stage: &impl Stage, setting: &str, value: &str) {
    stage.arrange("set", &format!("{setting} {value}"));
}

/// Sets a game rule.
pub fn gamerule(stage: &impl Stage, rule: &str, value: impl std::fmt::Display) {
    set(stage, "gamerule", &format!("{rule} {value}"));
}

/// Sets the time in ticks: 0 is sunrise, 6000 noon, 13000 night.
pub fn time(stage: &impl Stage, ticks: u64) {
    set(stage, "time", &ticks.to_string());
}

/// Sets `clear`, `rain` or `thunder`, and after a space optionally its length in ticks.
pub fn weather(stage: &impl Stage, weather: &str) {
    set(stage, "weather", weather);
}

/// Sets `peaceful`, `easy`, `normal` or `hard`.
pub fn difficulty(stage: &impl Stage, difficulty: &str) {
    set(stage, "difficulty", difficulty);
}

/// Freezes or unfreezes the game: blocks and entities stand still, while plugins act.
pub fn freeze(stage: &impl Stage, frozen: bool) {
    set(stage, "freeze", &frozen.to_string());
}

/// Puts the world border around `x`, `z`, at this width.
pub fn border(stage: &impl Stage, [x, z]: [f64; 2], width: f64) {
    set(stage, "border", &format!("{x} {z} {width}"));
}

/// Forces the chunk of the block at `x`, `z` to stay loaded.
pub fn forceload(stage: &impl Stage, [x, z]: [i32; 2]) {
    set(stage, "forceload", &format!("{x} {z}"));
}
