//! The UUID of an entity that is placed.

use orewyn_shared::world::ticks::TickRandom;

/// A UUID from the random source, so that a replay makes the same one.
pub(super) fn uuid(random: &mut TickRandom) -> [u8; 16] {
    let mut bytes = [0; 16];
    let (high, low) = bytes.split_at_mut(8);
    high.copy_from_slice(&random.next_u64().to_le_bytes());
    low.copy_from_slice(&random.next_u64().to_le_bytes());
    uuid::Builder::from_random_bytes(bytes)
        .into_uuid()
        .into_bytes()
}
