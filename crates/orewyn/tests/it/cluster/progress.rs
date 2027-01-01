//! A player's advancements follow them across game instances
//! ([ADR-0459](../../../../docs/adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).

use crate::common::clock;
use std::time::Duration;

use orewyn::tools::testclient::{Seen, TestClient};

use super::messages::WAIT;
use super::play::join;
use super::players::{carries, cluster, cluster_of_worlds};
use crate::advancements::Told;
use crate::common::folders::vanilla_advancements;
use crate::common::lists::{Lists, run};

const SWITCHES: i32 = 1000;
/// Longer than a switch takes to begin.
const RESEND: Duration = Duration::from_millis(100);
/// What holding a crafting table earns.
const ROOT: (&str, &str) = ("story/root", "crafting_table");

/// Moves to another game instance; `check`: it tells the client what it has earned.
async fn moves(ann: &mut TestClient, to: &str, check: bool) {
    // A command sent right after a join can be lost. `ask` would wait two
    // seconds to send it again, which a thousand switches cannot afford.
    let command = format!("instance {to}");
    let started = clock::now();
    'moving: loop {
        ann.command(&command).await.unwrap();
        while let Some(seen) = ann.next_seen(RESEND).await.unwrap() {
            match seen {
                Seen::Reconfigure => break 'moving,
                // Otherwise only the closed connection shows, at the next read.
                Seen::Disconnected(why) => panic!("kicked during `{command}`: {why}"),
                _ => {}
            }
        }
        assert!(clock::since(started) < WAIT, "nothing came of `{command}`");
    }
    ann.reconfigure().await.unwrap();
    // Waiting for the chunks takes a second, so only the checked switches do.
    if check {
        Told::default().hear(ann, ROOT.0, ROOT.1).await;
        assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    }
}

/// A switch that takes a second gets a command sent ten times, which the spam check of the
/// proxy must let an operator do.
#[tokio::test(flavor = "multi_thread")]
async fn the_proxy_does_not_kick_an_operator_who_sends_many_commands() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-spam");
    let cluster = cluster(dir.path(), &ops).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    for _ in 0..20 {
        ann.command("instance game-1").await.unwrap();
    }
    run(&mut ann, "scene give Ann 5 diamond").await;
    carries(&mut ann, 5).await;
    cluster.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thousand_switches_keep_items_and_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-progress");
    let worlds = ["game-1", "game-2"].map(|game| {
        let folder = dir.path().join(format!("{game}-world"));
        vanilla_advancements(&folder);
        format!(
            "storage = \"vanilla:anvil\"\npath = {:?}\n",
            folder.display()
        )
    });
    let cluster = cluster_of_worlds(dir.path(), &ops, [&worlds[0], &worlds[1]]).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 5 diamond").await;
    run(&mut ann, "scene give Ann 1 crafting_table").await;

    for n in 1..=SWITCHES {
        let to = if n % 2 == 1 { "game-2" } else { "game-1" };
        // Every so often, and on both instances, what arrived is checked.
        let check = n % 100 < 2 || n == SWITCHES;
        moves(&mut ann, to, check).await;
        if check {
            carries(&mut ann, 5).await;
        }
    }
    carries(&mut ann, 5).await;
    cluster.stop().await;
}
