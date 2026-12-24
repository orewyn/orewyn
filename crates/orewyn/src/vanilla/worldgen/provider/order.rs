//! The order in which a served world decorates its chunks
//! ([ADR 0370](../../../../../docs/adr/0370-served-chunks-are-decorated-once-in-a-colour-order.md)).
//!
//! Chunks have 9 colours, by `x mod 3` and `z mod 3`, and every chunk of one colour is decorated
//! before any of the next. Two chunks of one colour are 3 apart, so their 3 by 3 chunks never
//! meet, and the order between them does not matter.

use crate::vanilla::worldgen::math::java;

/// The turn of each colour, indexed `(x mod 3) * 3 + z mod 3`: of all 9! orders, this one needs
/// the fewest other decorations for one chunk (84).
const TURNS: [u8; 9] = [0, 1, 2, 4, 5, 3, 7, 6, 8];

/// How far apart, in chunks, two decorations can be and still touch the same chunk.
const REACH: i32 = 2;

fn turn((x, z): (i32, i32)) -> u8 {
    TURNS[java::index(x.rem_euclid(3) * 3 + z.rem_euclid(3))]
}

/// The chunks within `radius` of `pos`, in the order of their turns.
fn square((x, z): (i32, i32), radius: i32) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = (-radius..=radius)
        .flat_map(|dx| (-radius..=radius).map(move |dz| (x + dx, z + dz)))
        .collect();
    out.sort_by_key(|pos| (turn(*pos), *pos));
    out
}

/// The chunks whose decorations write into the chunk at `pos`, first first.
pub(super) fn writers(pos: (i32, i32)) -> Vec<(i32, i32)> {
    square(pos, 1)
}

/// The chunks that are decorated before the chunk at `pos` and write into a chunk that its
/// decoration reads, first first.
pub(super) fn before(pos: (i32, i32)) -> Vec<(i32, i32)> {
    let mine = turn(pos);
    let mut out = square(pos, REACH);
    out.retain(|other| turn(*other) < mine);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn chunks_of_one_turn_never_share_a_chunk() {
        for a in square((0, 0), 4) {
            for b in square(a, REACH) {
                assert!(a == b || turn(a) != turn(b), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn one_chunk_needs_at_most_84_decorations() {
        for pos in square((-7, 5), 1) {
            let mut seen = BTreeSet::new();
            let mut open = writers(pos);
            while let Some(next) = open.pop() {
                if seen.insert(next) {
                    open.extend(before(next));
                }
            }
            assert!(seen.len() <= 84, "{}", seen.len());
        }
    }
}
