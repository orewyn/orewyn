//! `host:placeholders`: a value that one plugin sets shows in the text of another, and a
//! provider that hangs or traps does not break that text (`cargo xtask plugins` builds the
//! plugins).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::lists::run;
use common::worlds::{join, message, seen};

/// Runs a command and waits for what the plugin answers with.
async fn ask(client: &mut TestClient, command: &str, answer: &Seen) {
    let mut all = run(client, command).await;
    for _ in 0..20 {
        if all.contains(answer) {
            return;
        }
        all.extend(seen(client, 100).await);
    }
    panic!("`{command}` was not answered with {answer:?}: {all:?}");
}

#[tokio::test]
async fn a_value_of_one_plugin_shows_in_the_sidebar_of_another() {
    let dir = common::packages::packages_of(&[
        "orewyn_test_placeholders",
        "orewyn_test_placeholders_provider",
    ]);
    let instance = common::plugins::start(&dir, "").await;
    let (mut ann, _) = join(&instance, "Ann").await;

    // Nobody set it yet: the fallback.
    ask(&mut ann, "show", &message("Coins: 0 Rank: none")).await;
    ask(&mut ann, "pay 12", &message("paid")).await;
    let line = Seen::SidebarLine("Coins: 12 Rank: none".into(), 1);
    ask(&mut ann, "board", &line).await;

    // A call over the deadline traps the provider; what it set stays.
    run(&mut ann, "hang").await;
    ask(&mut ann, "show", &message("Coins: 12 Rank: none")).await;

    // At the third trap the provider is paused, and what it set still shows.
    run(&mut ann, "boom").await;
    run(&mut ann, "boom").await;
    ask(&mut ann, "show", &message("Coins: 12 Rank: none")).await;
    instance.shutdown().await;
}
