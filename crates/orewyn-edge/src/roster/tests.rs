//! The bounds on the players of other proxies.

#![allow(clippy::unwrap_used, reason = "tests")]

use uuid::Uuid;

use super::{Member, Roster};
use crate::edge::directory::{MAX_ENTRY_BYTES, MAX_LISTED};
use crate::net::auth::session::{Profile, ProfileProperty};

fn member(n: usize, properties: Vec<ProfileProperty>) -> Member {
    Member {
        entity_id: 1,
        profile: Profile {
            id: Uuid::from_u128(u128::try_from(n).unwrap()),
            name: "alex".to_owned(),
            properties,
        },
        skin_parts: 0,
        allows_listing: false,
        vanished: false,
        nickname: None,
    }
}

fn property(value: usize) -> ProfileProperty {
    ProfileProperty {
        name: String::new(),
        value: "a".repeat(value),
        signature: None,
    }
}

#[test]
fn a_game_instance_introduces_no_more_than_the_limit() {
    let roster = Roster::default();
    for n in 0..=MAX_LISTED {
        roster.introduce(1, member(n, Vec::new()));
    }
    assert!(roster.get(Uuid::from_u128(0)).is_some());
    let past = Uuid::from_u128(u128::try_from(MAX_LISTED).unwrap());
    assert!(roster.get(past).is_none());
    // A later stay of one who is known still comes in.
    roster.introduce(2, member(0, vec![property(1)]));
    let first = roster.get(Uuid::from_u128(0)).unwrap();
    assert_eq!(first.profile.properties.len(), 1);
}

#[test]
fn a_player_over_the_size_limit_is_not_introduced() {
    let roster = Roster::default();
    roster.introduce(1, member(1, vec![property(MAX_ENTRY_BYTES)]));
    // Many empty properties take room too.
    roster.introduce(1, member(2, vec![property(0); MAX_ENTRY_BYTES / 16]));
    // A signed skin is far under it.
    roster.introduce(1, member(3, vec![property(4096)]));
    assert!(roster.get(Uuid::from_u128(1)).is_none());
    assert!(roster.get(Uuid::from_u128(2)).is_none());
    assert!(roster.get(Uuid::from_u128(3)).is_some());
}
