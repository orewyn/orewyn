//! What explosions take of a flat floor, and how much of its loot is left.

use orewyn::tools::testclient::{Other, TestClient};

use super::building::{item, state};
use super::mobs::dropped_stacks;

/// Whether the loot of the floor of `ground` that an explosion around `x z` took decayed
/// as `decay` says: without decay every block leaves its `loot`, with it most leave none.
pub fn assert_loot(
    client: &TestClient,
    got: &[Other],
    [x, z]: [i32; 2],
    (ground, loot): (&str, &str),
    decay: bool,
) {
    assert_ne!(state(ground), state("air"));
    let taken = (x - 7..=x + 7)
        .flat_map(|x| (z - 7..=z + 7).map(move |z| (x, z)))
        .flat_map(|(x, z)| (55..63).map(move |y| client.block_at(x, y, z)))
        .filter(|&s| s == state("air"))
        .count();
    let taken = i32::try_from(taken).unwrap();
    let loot = item(loot);
    let left: i32 = dropped_stacks(got)
        .into_iter()
        .filter(|&(item, _)| item == loot)
        .map(|(_, count)| count)
        .sum();
    // A blast leaves a quarter of them or less, so the bounds are far from both.
    assert!(taken >= 12, "only {taken} blocks went");
    if decay {
        assert!(left * 10 < taken * 6, "{left} of {taken}");
    } else {
        assert!(left * 10 >= taken * 9, "{left} of {taken}");
    }
}
