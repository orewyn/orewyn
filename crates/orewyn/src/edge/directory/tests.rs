//! The bound on what one game instance can list.

#![allow(clippy::unwrap_used, reason = "tests")]

use uuid::Uuid;

use super::{Directory, MAX_LISTED};
use crate::model::{GameMode, ListedPlayer, TabListing};

fn player(n: usize, order: i32) -> ListedPlayer {
    ListedPlayer {
        entry: TabListing {
            uuid: Uuid::from_u128(u128::try_from(n).unwrap()),
            mode: GameMode::Survival,
            name: None,
            order,
            listed: true,
        },
        name: format!("p{n}"),
        properties: Vec::new(),
    }
}

#[test]
fn a_game_instance_lists_no_more_than_the_limit() {
    let directory = Directory::default();
    for n in 0..MAX_LISTED + 10 {
        directory.list("game-1", player(n, 0));
    }
    assert_eq!(directory.elsewhere("game-2").len(), MAX_LISTED);
    // Those who are listed still change, and another instance has its own room.
    directory.list("game-1", player(0, 1));
    let first = directory.find_elsewhere("game-2", Uuid::from_u128(0));
    assert_eq!(first.unwrap().entry.order, 1);
    directory.list("game-3", player(MAX_LISTED + 10, 0));
    assert_eq!(directory.elsewhere("game-2").len(), MAX_LISTED + 1);
}
