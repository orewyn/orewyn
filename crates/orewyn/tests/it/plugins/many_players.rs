//! The host calls about many players at once: a plugin reads the beds and the stances of all
//! of them, and adds to their counters, in one call each.

use super::napping::{at_night, nap};
use crate::common::clock::hurry;
use crate::common::worlds::others_until;

use crate::common::beds::poses;

/// The pose of a player who sneaks.
const CROUCHING: u8 = 5;

#[tokio::test]
async fn a_plugin_asks_about_all_players_and_counts_for_them_in_one_call() {
    hurry();
    let (instance, _dir, mut ann, mut bob) = at_night("red_bed").await;
    nap(&mut ann, "sleep").await;
    bob.sneak(true).await.unwrap();
    others_until(&mut ann, |o| poses(o).contains(&CROUCHING)).await;

    let said = nap(&mut ann, "all").await;
    // The players come in no order that the test relies on.
    let answered = |who: &str| said.split(' ').any(|word| word == who);
    assert!(answered("bed/stands") && answered("up/sneaks"), "{said}");
    assert!(said.contains(" same=true refused: change 2: "), "{said}");
    assert!(said.contains("`test:made_up`"), "{said}");
    // Both jumps of each counted: the one before the refused change and the one after it.
    assert_eq!(nap(&mut ann, "jumps").await, "jumps 2");
    assert_eq!(nap(&mut bob, "jumps").await, "jumps 2");
    instance.shutdown().await;
}
