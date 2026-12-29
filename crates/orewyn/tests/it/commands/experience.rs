//! `experience` and `xp`: an operator gives, sets and asks experience (issue #2921).

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{joined, start, world};
use crate::common::rcon::{self, Rcon};
use crate::common::worlds::until;

/// Waits until the client's bar shows the level, the points into it and all points.
async fn shows(client: &mut TestClient, want: (i32, f32, i32)) {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let bar = |s: &Seen| match *s {
        Seen::Experience {
            level,
            progress,
            total,
        } => Some((level, progress, total)),
        _ => None,
    };
    let last = |got: &[Seen]| got.iter().rev().find_map(bar);
    let got = until(client, read, |got| last(got) == Some(want)).await;
    assert_eq!(last(&got), Some(want), "{got:?}");
}

async fn run(console: &mut Rcon, line: &str) -> String {
    console.command(line).await.unwrap()
}

#[tokio::test]
async fn experience_is_given_set_and_asked() {
    let config = world("survival", 0.5, None) + rcon::CONFIG;
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut console = rcon::logged_in(&instance).await;
    let console = &mut console;

    let said = run(console, "experience set Ann 30 levels").await;
    assert_eq!(said, "Set 30 experience levels on Ann");
    shows(&mut ann, (30, 0.0, 0)).await;

    // Level 30 holds 112 points.
    let said = run(console, "xp set Ann 56").await;
    assert_eq!(said, "Set 56 experience points on Ann");
    shows(&mut ann, (30, 0.5, 0)).await;
    let said = run(console, "xp query Ann points").await;
    assert_eq!(said, "Ann has 56 experience points");

    let said = run(console, "xp set Ann 112 points").await;
    assert!(said.starts_with("Cannot set experience points"), "{said}");

    let said = run(console, "xp add @a 56").await;
    assert_eq!(said, "Gave 56 experience points to Ann");
    shows(&mut ann, (31, 0.0, 56)).await;

    let said = run(console, "xp add Ann -100 levels").await;
    assert_eq!(said, "Gave -100 experience levels to Ann");
    shows(&mut ann, (0, 0.0, 0)).await;
    let said = run(console, "experience query Ann levels").await;
    assert_eq!(said, "Ann has 0 experience levels");
    instance.shutdown().await;
}
