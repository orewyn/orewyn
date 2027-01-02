//! One player who floods the instance costs no other player an action, a join or a leave.

use std::time::Duration;

use orewyn::model::{
    Acted, ClientAction, ClientChange, EdgeEvent, EdgeEvents, HeldKeys, edge_channel,
};
use uuid::Uuid;

#[test]
fn a_player_who_fills_the_queue_takes_no_place_of_another() {
    // The sizes of an instance.
    let (link, events) = edge_channel(4096, 256, Duration::from_secs(1));
    let (flooder, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let say = |who| {
        Acted::new(
            who,
            ClientAction::Chat(orewyn::model::ChatMessage::plain("hello")),
        )
        .unwrap()
    };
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

/// The keys of a player who holds sneak, or nothing.
fn sneaks(sneak: bool) -> HeldKeys {
    HeldKeys {
        sneak,
        ..HeldKeys::default()
    }
}

/// The players of the changes that wait, and who left.
fn drained(events: &EdgeEvents) -> (Vec<Uuid>, Vec<Uuid>) {
    let (mut changed, mut left) = (Vec::new(), Vec::new());
    for event in events.drain_presence() {
        match event {
            EdgeEvent::Client { uuid, .. } => changed.push(uuid),
            EdgeEvent::Left { uuid } => left.push(uuid),
            _ => {}
        }
    }
    (changed, left)
}

#[test]
fn a_leave_arrives_after_a_flood_of_client_changes() {
    // The sizes of an instance.
    let (link, events) = edge_channel(4096, 256, Duration::from_secs(1));
    let (flooder, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for i in 0..5000 {
        link.client(flooder, ClientChange::Keys(sneaks(i % 2 == 0)));
    }
    link.client(other, ClientChange::Keys(sneaks(true)));
    link.left(other);

    let (changed, left) = drained(&events);
    assert_eq!(left, [other]);
    assert_eq!(changed.iter().filter(|&&u| u == flooder).count(), 64);
    assert_eq!(changed.iter().filter(|&&u| u == other).count(), 1);

    // What was taken in leaves the share free again.
    link.client(flooder, ClientChange::Flying(true));
    assert_eq!(drained(&events).0, [flooder]);
}

#[test]
fn many_floods_leave_room_for_every_leave() {
    let (link, events) = edge_channel(4096, 256, Duration::from_secs(1));
    for player in 0..100 {
        for _ in 0..100 {
            link.client(Uuid::from_u128(player), ClientChange::Gliding);
        }
    }
    let leaving: Vec<Uuid> = (0..100).map(Uuid::from_u128).collect();
    for &player in &leaving {
        link.left(player);
    }

    let (changed, left) = drained(&events);
    assert_eq!(changed.len(), 2048);
    assert_eq!(left, leaving);
}
