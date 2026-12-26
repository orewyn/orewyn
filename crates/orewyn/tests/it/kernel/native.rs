//! The kernel with native plugins: players, queries, writes, decisions, traps.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::{Arc, Mutex};

use common::{Seen, handle_of, join, manifest, plugin, start, until};
use orewyn::kernel::TickOutput;
use orewyn::kernel::players::{PROFILE_SIZE, profile_row};
use orewyn::model::PlayerProfile;

pub(crate) const PLAYERS: &str = "[permissions]\nrequest = [\"host:players/read\"]\n\
                       [queries.players]\nread = [\"host:player/profile\"]\n";

#[tokio::test]
async fn players_are_entities_while_they_are_connected() {
    let seen: Seen = Arc::default();
    let sink = Arc::clone(&seen);
    let (p, _) = plugin(manifest("t:a", PLAYERS), move |input| {
        let q = &input.queries[0];
        if let Some(rows) = q.columns[0].data.clone() {
            *sink.lock().unwrap() = rows.chunks(PROFILE_SIZE).map(<[u8]>::to_vec).collect();
        }
        Ok(TickOutput::default())
    });
    let run = start(vec![p], 3);
    let a = join(&run.link, "Alex");
    let _b = join(&run.link, "Bo");
    until(|| seen.lock().unwrap().len() == 2).await;
    let alex = profile_row(&PlayerProfile {
        uuid: a,
        name: "Alex".to_owned(),
    });
    assert_eq!(seen.lock().unwrap()[0], alex, "rows arrive in join order");
    run.link.left(a);
    until(|| seen.lock().unwrap().len() == 1).await;
    run.kernel.shutdown();
}

#[tokio::test]
async fn an_unchanged_column_is_not_sent_again() {
    let calls: Arc<Mutex<Vec<(bool, bool)>>> = Arc::default();
    let log = Arc::clone(&calls);
    let (p, _) = plugin(manifest("t:a", PLAYERS), move |input| {
        let q = &input.queries[0];
        log.lock()
            .unwrap()
            .push((q.handles.is_some(), q.columns[0].data.is_some()));
        Ok(TickOutput::default())
    });
    let run = start(vec![p], 3);
    join(&run.link, "Alex");
    until(|| calls.lock().unwrap().len() >= 10).await;
    run.kernel.shutdown();
    let calls = calls.lock().unwrap();
    // Sent while the player arrives (the player, then its region, then its world: at
    // most one send for each tick of that), then not again while nothing changes.
    let sent = calls.iter().filter(|(h, c)| *h || *c).count();
    assert!(sent <= 4, "{calls:?}");
    assert!(
        calls.iter().rev().take(4).all(|c| *c == (false, false)),
        "{calls:?}"
    );
}

#[tokio::test]
async fn handles_in_a_query_resolve_to_live_players_and_go_stale() {
    let seen: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let (p, _) = plugin(manifest("t:a", PLAYERS), move |input| {
        if let Some(h) = &input.queries[0].handles {
            *sink.lock().unwrap() = h.clone();
        }
        Ok(TickOutput::default())
    });
    let run = start(vec![p], 3);
    let who = join(&run.link, "Alex");
    until(|| seen.lock().unwrap().len() == 8).await;
    let handle = handle_of(&seen.lock().unwrap())[0];
    assert!(run.handles.resolve(handle).is_some());
    run.link.left(who);
    until(|| run.handles.resolve(handle).is_none()).await;
    run.kernel.shutdown();
}
