//! The bound on what waits for one player.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::Arc;

use tokio::sync::{Semaphore, mpsc};
use uuid::Uuid;

use super::{PLAYER_BUDGET, State, Stay, queue};
use crate::model::PlayerCommand;

#[tokio::test]
async fn a_player_who_takes_nothing_is_dropped() {
    let mut state = State::default();
    let (to_edge, _queued) = mpsc::channel(8192);
    let task = state.handing.spawn(std::future::pending());
    let uuid = Uuid::from_u128(1);
    let budget = Arc::new(Semaphore::new(PLAYER_BUDGET));
    let stay = Stay {
        uuid,
        to_edge,
        budget,
        task,
        loaded: std::collections::BTreeMap::new(),
    };
    state.stays.insert(1, stay);
    state.players.insert(uuid, 1);
    let size = 1024 * 1024;
    let kept = (0..100)
        .take_while(|_| queue(&mut state, 1, PlayerCommand::ClearTitle, size))
        .count();
    assert_eq!(kept, PLAYER_BUDGET / size);
    assert!(state.stays.is_empty() && state.players.is_empty());
}
