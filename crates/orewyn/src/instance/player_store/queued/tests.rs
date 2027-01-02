use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};

use super::*;
use crate::model::{GameMode, SavedItems};

/// A storage that takes 10 ms for each write and holds nothing of anybody.
#[derive(Default)]
struct Slow {
    saves: AtomicU32,
}

impl PlayerStore for Slow {
    fn load(&self, _: Uuid) -> Loaded {
        Ok(None)
    }

    fn statistics(&self, _: Uuid) -> Statistics {
        Statistics::default()
    }

    fn save(&self, _: Uuid, _: &SavedPlayer) -> Result<(), String> {
        sleep_blocking(Duration::from_millis(10));
        self.saves.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn plugin_data(&self, _: Uuid) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    fn set_plugin_data(&self, _: Uuid, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

fn player(health: u8) -> serde_json::Result<SavedPlayer> {
    serde_json::from_value(serde_json::json!({
        "dimension": "minecraft:overworld",
        "position": [0.0, 64.0, 0.0],
        "rotation": [0.0, 0.0],
        "mode": GameMode::Survival,
        "flying": false,
        "items": SavedItems::default(),
        "health": health,
    }))
}

/// Whether saving 100 players returned at once, and the saves that a flush waited for.
fn save_100() -> Result<(bool, u32), Box<dyn std::error::Error>> {
    let slow = Arc::new(Slow::default());
    let theirs = Arc::clone(&slow);
    let store = Queued::start(theirs)?;
    let player = player(1)?;
    let started = SystemClock.now();
    for n in 0..100 {
        store.save(Uuid::from_u128(n), &player)?;
    }
    // A storage that is waited for takes a second.
    let at_once = SystemClock.now() - started < Duration::from_millis(500);
    store.flush();
    Ok((at_once, slow.saves.load(Ordering::Relaxed)))
}

#[test]
fn a_save_of_100_players_does_not_wait_for_a_slow_storage() {
    assert_eq!(save_100().ok(), Some((true, 100)));
}

type Values = Option<Vec<u8>>;

/// What a player who comes back during a save gets, and its values before and after one
/// is stored.
fn come_back() -> Result<(bool, Values, Values), Box<dyn std::error::Error>> {
    let store = Queued::start(Arc::new(Slow::default()))?;
    let uuid = Uuid::from_u128(1);
    store.coming(uuid);
    let saved = player(7)?;
    store.save(uuid, &saved)?;
    let got = store.load(uuid)? == Some(saved);
    let before = store.plugin_data(uuid)?;
    store.set_plugin_data(uuid, &[1])?;
    Ok((got, before, store.plugin_data(uuid)?))
}

#[test]
fn a_player_who_comes_back_gets_the_save_that_is_under_way() {
    let expected = (true, Some(Vec::new()), Some(vec![1]));
    assert_eq!(come_back().ok(), Some(expected));
}
