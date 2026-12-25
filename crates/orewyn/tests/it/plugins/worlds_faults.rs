//! Faults in one world: a trap, and a write outside the rows of a copy.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, WORLD_SCOPE, join, message, respawn, seen};

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);

fn started(world: &str) -> usize {
    common::logs::lines()
        .iter()
        .filter(|l| l.contains("test:world-trapper started at world scope") && l.contains(world))
        .count()
}

#[tokio::test]
async fn a_trap_ends_one_copy_and_after_the_limit_the_plugin_is_off_in_every_world() {
    common::logs::capture();
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-trapper", "extension", &["world"], ""),
            world("test:world-mover-arena", "extension", &[], ""),
        ],
    )])
    .set("test:world-trapper", WORLD_SCOPE);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    assert_eq!(
        (started("`orewyn:lobby`"), started("`orewyn:arena`")),
        (1, 1)
    );
    // Every joiner is moved to the arena, where the copy traps. The lobby copy tells the joiner it is alive.
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        seen(&mut ann, 700).await,
        [
            respawn("orewyn:arena", ARENA),
            message("alive in orewyn:lobby")
        ]
    );
    assert_eq!(
        started("`orewyn:arena`"),
        2,
        "a new arena copy got `start` again"
    );
    assert_eq!(
        started("`orewyn:lobby`"),
        1,
        "the lobby copy was not renewed"
    );
    let (mut bob, _) = join(&instance, "Bob").await;
    assert_eq!(
        seen(&mut bob, 700).await,
        [
            respawn("orewyn:arena", ARENA),
            message("alive in orewyn:lobby")
        ]
    );
    assert!(instance.kernel_stats().disabled_plugins().is_empty());
    // The third trap, across copies, turns the plugin off everywhere.
    let (mut cat, _) = join(&instance, "Cat").await;
    assert_eq!(
        seen(&mut cat, 700).await,
        [
            respawn("orewyn:arena", ARENA),
            message("alive in orewyn:lobby")
        ]
    );
    let off = instance.kernel_stats().disabled_plugins();
    assert_eq!(off.len(), 1, "{off:?}");
    assert!(
        off[0].0 == "test:world-trapper" && off[0].1.contains("traps"),
        "{off:?}"
    );
    let (mut dan, _) = join(&instance, "Dan").await;
    assert_eq!(
        seen(&mut dan, 700).await,
        [respawn("orewyn:arena", ARENA)],
        "no copy answers any more"
    );
    // Nobody was disconnected by any of it.
    let kept = ann
        .keep_alive_for(Duration::from_millis(500), true)
        .await
        .unwrap();
    assert!(
        matches!(kept, orewyn::tools::testclient::KeptAlive::Open(_)),
        "{kept:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_write_for_rows_the_copy_did_not_get_is_refused_and_the_log_names_the_world() {
    common::logs::capture();
    let q = "[components.\"test:world-mark\"]\nsize = 4\n[queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:world-mark\"]";
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-rogue", "extension", &["world"], q),
            world("test:world-mover2-arena", "extension", &[], ""),
        ],
    )])
    .set("test:world-rogue", WORLD_SCOPE);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 600).await;
    assert!(
        common::logs::has_line(&[
            "write refused",
            "plugin.id=test:world-rogue",
            "minecraft.world.id=orewyn:arena"
        ]),
        "{:#?}",
        common::logs::lines()
    );
    let lobby_refused = common::logs::lines().iter().any(|l| {
        l.contains("write refused")
            && l.contains("plugin.id=test:world-rogue")
            && l.contains("minecraft.world.id=orewyn:lobby")
    });
    assert!(
        !lobby_refused,
        "the lobby copy writes its own rows, so its writes apply"
    );
    instance.shutdown().await;
}
