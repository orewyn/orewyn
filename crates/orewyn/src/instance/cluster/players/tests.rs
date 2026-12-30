use crate::clock::SystemClock;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use uuid::Uuid;

use super::{Hold, PlayerHolds, key, lock};
use crate::instance::cluster::Outbox;

/// The service tells the holder of a player that another instance waits for them. That
/// notice can arrive after the player has left and come back, while the new stay still
/// claims them. It must not end that stay (#2726).
#[tokio::test]
async fn only_a_player_who_is_held_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let outbox = Outbox::open(&dir.path().join("outbox.db")).await.unwrap();
    let holds = PlayerHolds::new(outbox, Arc::new(SystemClock));
    let given_up = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&given_up);
    holds.on_wanted(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let player = Uuid::from_u128(1);

    holds.wanted(&key(player));
    assert_eq!(given_up.load(Ordering::SeqCst), 0);

    let hold = Hold {
        epoch: 1,
        data: None,
        version: 0,
        kept: 0,
        coming: 0,
        here: true,
    };
    lock(&holds.0.holds).insert(player, hold);
    holds.wanted(&key(player));
    assert_eq!(given_up.load(Ordering::SeqCst), 1);
}
