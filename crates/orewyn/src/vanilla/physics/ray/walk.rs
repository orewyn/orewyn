//! The blocks that a line crosses, as vanilla's `BlockGetter.traverseBlocks` walks them.

/// Vanilla moves both ends of a line by this share of it, outwards.
const NUDGE: f64 = 1.0e-7;

#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(super) fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The walk of a line along one axis: the block, the next one, and the share of the line at
/// which it gets there.
struct Axis {
    block: i32,
    step: i32,
    next: f64,
    every: f64,
}

impl Axis {
    fn new(from: f64, to: f64) -> Self {
        let way = to - from;
        let step = if way > 0.0 {
            1
        } else if way < 0.0 {
            -1
        } else {
            0
        };
        let every = f64::from(step) / way;
        // A way too short to divide by does not leave its block: without this the walk
        // would never end by itself.
        let step = if every.is_finite() { step } else { 0 };
        let every = if step == 0 { f64::MAX } else { every };
        let part = from - from.floor();
        let next = every * if step > 0 { 1.0 - part } else { part };
        Self {
            block: floor(from),
            step,
            next: if step == 0 { f64::MAX } else { next },
            every,
        }
    }

    fn walk(&mut self) {
        self.block = self.block.saturating_add(self.step);
        self.next += self.every;
    }
}

/// Visits the blocks that a line crosses, in order, until `visit` answers, at most `most`.
pub(super) fn walk<T>(
    from: [f64; 3],
    to: [f64; 3],
    most: usize,
    mut visit: impl FnMut([i32; 3]) -> Option<T>,
) -> Option<T> {
    if from.map(f64::to_bits) == to.map(f64::to_bits) {
        return None;
    }
    let stretch = |a: f64, b: f64| a + -NUDGE * (b - a);
    let [fx, fy, fz] = from;
    let [tx, ty, tz] = to;
    let mut x = Axis::new(stretch(fx, tx), stretch(tx, fx));
    let mut y = Axis::new(stretch(fy, ty), stretch(ty, fy));
    let mut z = Axis::new(stretch(fz, tz), stretch(tz, fz));
    for _ in 0..most {
        if let Some(found) = visit([x.block, y.block, z.block]) {
            return Some(found);
        }
        if x.next > 1.0 && y.next > 1.0 && z.next > 1.0 {
            break;
        }
        if x.next < y.next {
            if x.next < z.next {
                x.walk();
            } else {
                z.walk();
            }
        } else if y.next < z.next {
            y.walk();
        } else {
            z.walk();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_too_short_to_divide_by_visits_one_block() {
        let mut visits = 0;
        let found = walk([0.0, 0.5, 0.5], [-5.0e-324, 0.5, 0.5], 1000, |_| {
            visits += 1;
            None::<()>
        });
        assert_eq!((found, visits), (None, 1));
    }
}
