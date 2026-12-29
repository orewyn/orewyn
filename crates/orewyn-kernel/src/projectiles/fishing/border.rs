//! The bobber at the world border, as vanilla's `FishingHook`: a flight that would leave it
//! turns back, and no move takes the box of the bobber through it.

use orewyn_shared::world::border::Bounds;

/// What vanilla leaves of the velocity of a bobber that the border turns back.
const BOUNCE: f64 = -0.1;
/// How far inside the far edges a way that leaves the border is cut.
const INSIDE: f64 = 9.999_999_747_378_752e-6;
/// How far a box may be into the border and still only touch it.
const TOUCH: f64 = 1.0e-7;

/// Where the way from `from` to `to` ends, if it leaves the border.
pub(super) fn cut(bounds: &Bounds, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let inside = |[x, _, z]: [f64; 3]| bounds.contains(x, z, 0.0);
    (inside(from) && !inside(to)).then(|| {
        [
            to[0].clamp(bounds.min_x, bounds.max_x - INSIDE),
            to[1],
            to[2].clamp(bounds.min_z, bounds.max_z - INSIDE),
        ]
    })
}

/// The velocity of a bobber that the border turned back.
pub(super) fn bounced(velocity: [f64; 3]) -> [f64; 3] {
    velocity.map(|v| v * BOUNCE)
}

/// How much of `moved` the border allows a box of `size` at `at`. Only what starts inside is
/// held, and the wall stands on whole blocks, as in vanilla.
pub(super) fn held(bounds: &Bounds, at: [f64; 3], size: f64, mut moved: [f64; 3]) -> [f64; 3] {
    if !bounds.contains(at[0], at[2], size) {
        return moved;
    }
    let walls = [
        (0, bounds.min_x, bounds.max_x),
        (2, bounds.min_z, bounds.max_z),
    ];
    for (axis, min, max) in walls {
        let low = min.floor() - (at[axis] - size / 2.0);
        let high = max.ceil() - (at[axis] + size / 2.0);
        if moved[axis] > 0.0 && high >= -TOUCH {
            moved[axis] = moved[axis].min(high);
        } else if moved[axis] < 0.0 && low <= TOUCH {
            moved[axis] = moved[axis].max(low);
        }
    }
    moved
}
