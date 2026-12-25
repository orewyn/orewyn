//! `vanilla:mobs/squid` and `glow_squid`, as `Squid` and `GlowSquid` of 26.4.1. They move by
//! their own mind ([`super::behaviour::SquidMind`]); no player feeds, tames or leads them.
//!
//! `ponytail:` no baby squids and no leash, which vanilla allows. Upgrade path: the group
//! data of `AgeableMob` at spawn, and a pull of the leash in the mind.

pub(super) const SQUIDS: [&str; 2] = ["glow_squid", "squid"];
/// The `max_health` attribute.
pub(super) const HEALTH: f32 = 10.0;
