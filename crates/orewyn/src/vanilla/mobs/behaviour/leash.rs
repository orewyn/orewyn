//! Walking after whoever holds the leash, as `PathfinderMob.closeRangeLeashBehaviour` of
//! 26.4.1: up to 2 blocks, whatever the goals ask. The pull of a taut leash and its break are
//! the kernel's, as no mind decides them.

use super::Wanted;

/// How near the mob comes to its holder.
const NEAR: f64 = 2.0;
/// The speed modifier of following a leash.
const SPEED: f32 = 1.0;

pub(super) fn wanted(feet: [f64; 3], holder: [f64; 3]) -> Wanted {
    let far: f64 = (0..3).map(|i| (holder[i] - feet[i]).powi(2)).sum();
    if far > NEAR * NEAR {
        Wanted::Follow(holder, SPEED)
    } else {
        Wanted::Stay
    }
}
