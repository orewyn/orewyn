//! Worlds in the kernel: moves, unload and limits, with native test plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;
use crate::kernel::fixtures;

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use common::{Running, by, join_rx, manifest, start_in, until, world_change};
use fixtures::{CreateVoid, native};
use orewyn::kernel::{PluginSlot, TickOutput, WorldEvent};
use orewyn::model::{PlayerCommand, WorldInfo, WorldSet};
use orewyn::plugin::WorldSelect;

fn set(max: usize) -> WorldSet {
    let w = |id: &str, y: f64| WorldInfo {
        id: id.to_owned(),
        spawn: (0.5, y, 0.5),
    };
    WorldSet {
        hardcore: std::collections::BTreeSet::new(),
        default: "t:lobby".to_owned(),
        max,
        worlds: vec![w("t:arena", 100.0), w("t:lobby", 64.0)],
    }
}

type Events = Arc<Mutex<Vec<WorldEvent>>>;

/// A plugin that records the events it gets.
fn recorder(select: WorldSelect, events: &Events) -> PluginSlot {
    let events = Arc::clone(events);
    let m = manifest(
        "t:rec",
        "[events.\"orewyn:world/player-entered\"]\n[events.\"orewyn:world/player-left\"]\n",
    );
    let handler = native(Arc::new(AtomicU32::new(0)), move |i| {
        events.lock().unwrap().extend(i.events.iter().cloned());
        Ok(TickOutput::default())
    });
    PluginSlot::new(m, Box::new(handler)).selecting(select)
}

fn running(max: usize, plugins: Vec<PluginSlot>) -> Running {
    start_in(plugins, set(max), 3)
}

#[tokio::test]
async fn a_plugin_gets_the_events_of_the_worlds_where_it_is_enabled() {
    let (all, lobby): (Events, Events) = Default::default();
    let r = running(8, vec![recorder(WorldSelect::All, &all)]);
    let only = recorder(WorldSelect::Patterns(vec!["t:lobby".into()]), &lobby);
    let other = running(8, vec![only]);
    for (running, events, expected) in [(&r, &all, 3), (&other, &lobby, 2)] {
        let (_uuid, mut rx) = join_rx(&running.link, "Ann");
        until(|| !events.lock().unwrap().is_empty()).await;
        let player = events.lock().unwrap()[0].player;
        let arena = running.worlds.row("t:arena").unwrap().handle;
        running
            .worlds
            .move_player(&by(), player, arena, None)
            .unwrap();
        until(|| events.lock().unwrap().len() == expected).await;
        let respawn = world_change(&mut rx).await.unwrap();
        assert_eq!(
            respawn,
            PlayerCommand::Respawn(WorldInfo {
                id: "t:arena".to_owned(),
                spawn: (0.5, 100.0, 0.5)
            })
        );
    }
    // `left` in the old world, then `entered` in the new one.
    let seen = all.lock().unwrap().clone();
    assert_eq!(
        (seen[1].event, &*seen[1].other),
        (orewyn::kernel::LEFT, "t:arena")
    );
    assert_eq!((&*seen[2].world, &*seen[2].other), ("t:arena", "t:lobby"));
    r.kernel.shutdown();
    other.kernel.shutdown();
}

#[tokio::test]
async fn unloading_a_world_moves_its_players_to_the_default_world() {
    let events: Events = Arc::default();
    let rec = recorder(
        WorldSelect::Patterns(vec!["t:lobby".into(), "t:temp-*".into()]),
        &events,
    );
    let r = running(8, vec![rec]);
    let temp = r
        .worlds
        .create_void(&by(), "t:temp-1", (1.0, 2.0, 3.0))
        .unwrap();
    until(|| r.worlds.row("t:temp-1").is_some()).await;
    let (_uuid, mut rx) = join_rx(&r.link, "Ann");
    until(|| !events.lock().unwrap().is_empty()).await;
    let player = events.lock().unwrap()[0].player;
    r.worlds.move_player(&by(), player, temp, None).unwrap();
    until(|| r.worlds.row("t:temp-1").is_some_and(|w| w.players == 1)).await;
    assert!(
        matches!(world_change(&mut rx).await, Some(PlayerCommand::Respawn(w)) if w.id == "t:temp-1" && w.spawn == (1.0, 2.0, 3.0))
    );
    r.worlds.unload(&by(), temp).unwrap();
    until(|| r.worlds.row("t:temp-1").is_none()).await;
    assert!(
        matches!(world_change(&mut rx).await, Some(PlayerCommand::Respawn(w)) if w.id == "t:lobby")
    );
    assert_eq!(r.worlds.row("t:lobby").unwrap().players, 1);
    assert!(
        r.worlds
            .unload(&by(), r.worlds.row("t:lobby").unwrap().handle)
            .is_err(),
        "a persistent world cannot unload"
    );
    r.kernel.shutdown();
}

#[tokio::test]
async fn worlds_max_bounds_temporary_worlds_and_ids_are_checked() {
    let r = running(3, Vec::new());
    assert!(
        r.worlds
            .create_void(&by(), "t:one", (0.0, 0.0, 0.0))
            .is_ok()
    );
    let over = r
        .worlds
        .create_void(&by(), "t:two", (0.0, 0.0, 0.0))
        .unwrap_err();
    assert!(over.contains("worlds.max"), "{over}");
    until(|| r.worlds.row("t:one").is_some()).await;
    assert!(
        r.worlds
            .create_void(&by(), "t:one", (0.0, 0.0, 0.0))
            .unwrap_err()
            .contains("exists")
    );
    assert!(
        r.worlds
            .create_void(&by(), "minecraft:the_end", (0.0, 0.0, 0.0))
            .is_err()
    );
    assert!(
        r.worlds
            .create_void(&by(), "nope", (0.0, 0.0, 0.0))
            .is_err()
    );
    r.kernel.shutdown();
}
