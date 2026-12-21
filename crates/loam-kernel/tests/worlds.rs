//! Worlds in the kernel: moves, unload, limits, copies and traps, with
//! native test plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Native, Running, join_rx, manifest, start_in, until};
use loam_kernel::{
    CopyFactory, CopyRequest, PluginFault, PluginInstance, ScopeContext, TickInput, TickOutput,
    WorldEvent, WorldPlugin,
};
use loam_model::{PlayerCommand, WorldInfo, WorldSet};
use loam_plugin::WorldSelect;

fn by(world: Option<&str>) -> loam_kernel::Sender<'_> {
    loam_kernel::Sender {
        plugin: "t:p",
        world,
        region: 0,
    }
}

fn set(max: usize) -> WorldSet {
    let w = |id: &str, y: f64| WorldInfo {
        id: id.to_owned(),
        spawn: (0.5, y, 0.5),
    };
    WorldSet {
        default: "t:lobby".to_owned(),
        max,
        worlds: vec![w("t:arena", 100.0), w("t:lobby", 64.0)],
    }
}

/// Makes a copy from a closure that gets the world of the copy.
struct Maker<F>(F);

impl<F> CopyFactory for Maker<F>
where
    F: Fn(&ScopeContext) -> Native + Send,
{
    fn start(&self, c: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new((self.0)(c)))
    }
}

fn native(
    traps: Arc<AtomicU32>,
    f: impl FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send + 'static,
) -> Native {
    Native {
        handler: Box::new(f),
        traps,
    }
}

type Events = Arc<Mutex<Vec<(String, WorldEvent)>>>;

/// A world-scope plugin whose copies record the events they get, with their world.
fn recorder(select: WorldSelect, events: &Events) -> WorldPlugin {
    let events = Arc::clone(events);
    let m = manifest(
        "t:rec",
        "[scaling]\nsafe = [\"world\"]\n[events.\"loam:world/player-entered\"]\n[events.\"loam:world/player-left\"]\n",
    );
    let maker = Maker(move |c: &ScopeContext| {
        let (events, world) = (Arc::clone(&events), c.world.clone());
        native(Arc::new(AtomicU32::new(0)), move |i| {
            for e in &i.events {
                events.lock().unwrap().push((world.clone(), e.clone()));
            }
            Ok(TickOutput::default())
        })
    });
    WorldPlugin::new(m, select, Box::new(maker))
}

fn running(max: usize, plugins: Vec<WorldPlugin>) -> Running {
    start_in(Vec::new(), plugins, set(max), 3)
}

#[tokio::test]
async fn each_copy_gets_the_events_of_its_world_only() {
    let events: Events = Arc::default();
    let r = running(8, vec![recorder(WorldSelect::All, &events)]);
    let (_uuid, mut rx) = join_rx(&r.link, "Ann");
    until(|| !events.lock().unwrap().is_empty()).await;
    {
        let seen = events.lock().unwrap();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(seen[0].0, "t:lobby");
        assert_eq!(seen[0].1.world, "t:lobby");
        assert_eq!(seen[0].1.other, "", "no world to come from at join");
    }
    let arena = r.worlds.row("t:arena").unwrap().handle;
    let player = events.lock().unwrap()[0].1.player;
    r.worlds.move_player(&by(None), player, arena).unwrap();
    until(|| events.lock().unwrap().len() == 3).await;
    let seen = events.lock().unwrap().clone();
    // `left` in the old world, then `entered` in the new one, each only in the copy of its world.
    let left = seen
        .iter()
        .find(|(_, e)| e.event == loam_kernel::LEFT)
        .unwrap();
    let entered = seen
        .iter()
        .find(|(_, e)| e.event == loam_kernel::ENTERED && e.other == "t:lobby")
        .unwrap();
    assert_eq!(
        (left.0.as_str(), left.1.other.as_str()),
        ("t:lobby", "t:arena")
    );
    assert_eq!(entered.0, "t:arena");
    let respawn = rx.recv().await.unwrap();
    assert_eq!(
        respawn,
        PlayerCommand::Respawn(WorldInfo {
            id: "t:arena".to_owned(),
            spawn: (0.5, 100.0, 0.5)
        })
    );
    r.kernel.shutdown();
}

#[tokio::test]
async fn unloading_a_world_moves_its_players_to_the_default_world_and_ends_its_copies() {
    let events: Events = Arc::default();
    let rec = recorder(
        WorldSelect::Patterns(vec!["t:lobby".into(), "t:temp-*".into()]),
        &events,
    );
    let r = running(8, vec![rec]);
    let temp = r
        .worlds
        .create(
            &by(None),
            "t:temp-1",
            Some((1.0, 2.0, 3.0)),
            CopyRequest::default(),
        )
        .unwrap();
    until(|| r.worlds.row("t:temp-1").is_some()).await;
    let (_uuid, mut rx) = join_rx(&r.link, "Ann");
    until(|| !events.lock().unwrap().is_empty()).await;
    let player = events.lock().unwrap()[0].1.player;
    r.worlds.move_player(&by(None), player, temp).unwrap();
    until(|| r.worlds.row("t:temp-1").is_some_and(|w| w.players == 1)).await;
    assert!(
        matches!(rx.recv().await, Some(PlayerCommand::Respawn(w)) if w.id == "t:temp-1" && w.spawn == (1.0, 2.0, 3.0))
    );
    r.worlds.unload(&by(None), temp).unwrap();
    until(|| r.worlds.row("t:temp-1").is_none()).await;
    assert!(matches!(rx.recv().await, Some(PlayerCommand::Respawn(w)) if w.id == "t:lobby"));
    assert_eq!(r.worlds.row("t:lobby").unwrap().players, 1);
    assert!(
        r.worlds
            .unload(&by(None), r.worlds.row("t:lobby").unwrap().handle)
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
            .create(
                &by(None),
                "t:one",
                Some((0.0, 0.0, 0.0)),
                CopyRequest::default()
            )
            .is_ok()
    );
    let over = r
        .worlds
        .create(
            &by(None),
            "t:two",
            Some((0.0, 0.0, 0.0)),
            CopyRequest::default(),
        )
        .unwrap_err();
    assert!(over.contains("worlds.max"), "{over}");
    until(|| r.worlds.row("t:one").is_some()).await;
    assert!(
        r.worlds
            .create(
                &by(None),
                "t:one",
                Some((0.0, 0.0, 0.0)),
                CopyRequest::default()
            )
            .unwrap_err()
            .contains("exists")
    );
    assert!(
        r.worlds
            .create(
                &by(None),
                "minecraft:the_end",
                Some((0.0, 0.0, 0.0)),
                CopyRequest::default()
            )
            .is_err()
    );
    assert!(
        r.worlds
            .create(
                &by(None),
                "nope",
                Some((0.0, 0.0, 0.0)),
                CopyRequest::default()
            )
            .is_err()
    );
    r.kernel.shutdown();
}

#[tokio::test]
async fn bus_limits_and_scope_are_enforced_at_send() {
    let r = running(8, Vec::new());
    let arena = r.worlds.row("t:arena").unwrap().handle;
    let big = vec![0u8; 64 * 1024 + 1];
    let from = Some("t:lobby");
    assert!(
        r.worlds
            .bus_send(&by(from), arena, &big)
            .unwrap_err()
            .contains("over the limit")
    );
    assert!(
        r.worlds
            .bus_send(&by(from), arena, &big[..64 * 1024])
            .is_ok()
    );
    assert!(
        r.worlds
            .bus_send(&by(None), arena, b"x")
            .unwrap_err()
            .contains("world scope")
    );
    let lobby = r.worlds.row("t:lobby").unwrap().handle;
    let player = r.worlds.bus_send(&by(from), lobby, b"x");
    assert!(player.is_ok());
    // One copy may send 1,024 messages in a tick; the next is refused. A tick can turn
    // while this loop runs, so look for any refusal in a long run.
    let refused = (0..4000).find_map(|_| r.worlds.bus_send(&by(from), arena, b"x").err());
    assert!(refused.is_some_and(|e| e.contains("messages in one tick")));
    r.kernel.shutdown();
}

#[tokio::test]
async fn traps_count_across_the_copies_of_one_plugin_and_disable_it_everywhere() {
    let traps = Arc::new(AtomicU32::new(0));
    let t = Arc::clone(&traps);
    let m = manifest(
        "t:flaky",
        "[scaling]\nsafe = [\"world\"]\n[events.\"loam:world/player-entered\"]\n",
    );
    let maker = Maker(move |_: &ScopeContext| {
        let t = Arc::clone(&t);
        native(Arc::clone(&t), move |i| {
            if !i.events.is_empty() {
                t.fetch_add(1, Ordering::Relaxed);
            }
            Ok(TickOutput::default())
        })
    });
    let wp = WorldPlugin::new(m, WorldSelect::All, Box::new(maker));
    let r = running(8, vec![wp]);
    for name in ["Ann", "Bob", "Cat"] {
        let _rx = join_rx(&r.link, name);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    let stats = r.kernel.stats();
    until(|| !stats.disabled_plugins().is_empty()).await;
    let off = stats.disabled_plugins();
    assert!(off.len() == 1 && off[0].0 == "t:flaky", "{off:?}");
    r.kernel.shutdown();
}
