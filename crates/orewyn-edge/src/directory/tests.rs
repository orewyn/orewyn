//! The bounds on what one game instance can list.

#![allow(clippy::unwrap_used, reason = "tests")]

use uuid::Uuid;

use super::{Directory, MAX_ENTRY_BYTES, MAX_LISTED};
use crate::model::{GameMode, ListedPlayer, TabListing};

fn player(n: usize, order: i32) -> ListedPlayer {
    ListedPlayer {
        entry: TabListing {
            nick: None,
            skin: None,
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

#[test]
fn an_entry_over_the_size_limit_is_not_listed() {
    let directory = Directory::default();
    let mut large = player(1, 0);
    large.properties = vec![("textures".to_owned(), "a".repeat(MAX_ENTRY_BYTES), None)];
    directory.list("game-1", large);
    let mut skinned = player(2, 0);
    skinned.properties = vec![("textures".to_owned(), "a".repeat(4096), None)];
    directory.list("game-1", skinned);
    let listed = directory.elsewhere("game-2");
    assert_eq!(listed.keys().collect::<Vec<_>>(), [&Uuid::from_u128(2)]);
}
