//! The clock of the instances under test. It runs [`SPEED`] times as fast as a real one, and
//! a wait in a test lasts as many ticks as it would at 20 a second (ADR-0840).

use std::time::Duration;

use orewyn::config::Config;

/// How many times as fast as 20 ticks a second the tests run.
const SPEED: u32 = 5;

/// The least a wait lasts: what is sent in a tick still has to arrive.
const LEAST: Duration = Duration::from_millis(100);

/// `config` with the clock of the tests.
pub fn fast(mut config: Config) -> Config {
    config.tick_length /= SPEED;
    config
}

/// How long `ms` milliseconds of game time take.
pub fn game(ms: u64) -> Duration {
    (Duration::from_millis(ms) / SPEED).max(LEAST)
}
