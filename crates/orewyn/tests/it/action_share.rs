//! One player who floods the instance costs no other player an action.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::model::{Acted, ClientAction, edge_channel};
use uuid::Uuid;

#[test]
fn a_player_who_fills_the_queue_takes_no_place_of_another() {
    // The sizes of an instance.
    let (link, events) = edge_channel(4096, 256, Duration::from_secs(1));
    let (flooder, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let say = |who| Acted::new(who, ClientAction::Chat("hello".to_owned())).unwrap();
    for _ in 0..20_000 {
        link.acted(say(flooder));
    }
    link.acted(say(other));

    let queued = events.drain_actions();
    assert_eq!(queued.iter().filter(|a| a.uuid == flooder).count(), 1024);
    assert_eq!(queued.iter().filter(|a| a.uuid == other).count(), 1);

    // What was taken in leaves the share free again.
    link.acted(say(flooder));
    assert_eq!(events.drain_actions().len(), 1);
}
