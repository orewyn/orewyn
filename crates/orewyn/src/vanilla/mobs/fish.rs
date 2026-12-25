//! `vanilla:mobs/cod`, `salmon`, `tropical_fish` and `pufferfish`, as `AbstractFish` of
//! 26.4.1. They swim by their own mind ([`super::behaviour::FishMind`]); no player feeds,
//! tames or leads them.

pub(super) const FISH: [&str; 4] = ["cod", "pufferfish", "salmon", "tropical_fish"];
/// The `max_health` attribute.
pub(super) const HEALTH: f32 = 3.0;
