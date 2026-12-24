//! What death drops, and the orbs that experience drops as.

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
