//! The seed that a world runs with.

use crate::clock::Clock;
use orewyn_shared::world::seed_from_text;

fn random_seed(clock: &dyn Clock) -> i64 {
    let t = clock
        .wall()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    i64::try_from(t & u128::from(u64::MAX >> 1)).unwrap_or(0)
}

/// The seed of `world`: the one that storage keeps, else the config's, else a random one.
pub(crate) fn world_seed(
    world: &str,
    configured: &str,
    kept: Option<i64>,
    clock: &dyn Clock,
) -> i64 {
    let configured = seed_from_text(configured);
    if let (Some(kept), Some(set)) = (kept, configured)
        && kept != set
    {
        tracing::warn!(
            minecraft.world.id = world,
            "the config seed {set} differs from the seed {kept} that storage keeps; the stored seed wins"
        );
    }
    kept.or(configured).unwrap_or_else(|| random_seed(clock))
}
