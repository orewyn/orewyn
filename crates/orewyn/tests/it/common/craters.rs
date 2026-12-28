//! What explosions take of a flat floor, and how much of its loot is left.

use orewyn::tools::testclient::{Other, TestClient};

use super::building::{item, state};
use super::mobs::dropped_stacks;

/// How many blocks of `ground` the client sees around `x z`, those above the floor too.
pub fn ground_around(client: &TestClient, [x, z]: [i32; 2], ground: &str) -> i32 {
    let ground = state(ground);
    assert_ne!(ground, None);
    let count = (x - 7..=x + 7)
        .flat_map(|x| (z - 7..=z + 7).map(move |z| (x, z)))
        .flat_map(|(x, z)| (55..72).map(move |y| client.block_at(x, y, z)))
        .filter(|&s| s == ground)
        .count();
    i32::try_from(count).unwrap()
}

/// Whether the `loot` of the blocks that an explosion took decayed as `decay` says:
/// without decay every block leaves it, with it most leave none.
pub fn assert_loot(got: &[Other], taken: i32, loot: &str, decay: bool) {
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
