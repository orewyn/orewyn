//! `host:display`: a plugin adds, removes and replaces the words that Tab suggests in a
//! player's chat (ADR-3734).

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen, seen_until};
use orewyn::tools::testclient::{Seen, TestClient};

/// The lists of words among what the client saw.
fn lists(seen: &[Seen]) -> Vec<Vec<String>> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::ChatWords(w) => Some(w.clone()),
            _ => None,
        })
        .collect()
}

async fn no_words(client: &mut TestClient, ms: u64) {
    nothing_for(client, ms, |s| matches!(s, Seen::ChatWords(_))).await;
}

/// Says `line`, then waits for the words that the client has now, which are `want`.
async fn has(client: &mut TestClient, line: &str, want: &[&str]) {
    client.say(line).await.unwrap();
    let got = seen_until(client, |_, got| !lists(got).is_empty()).await;
    assert_eq!(lists(&got), [want], "after {line:?}");
    no_words(client, 300).await;
}

/// Says `line`, which the host refuses with `reason`, and changes nothing.
async fn refused(client: &mut TestClient, line: &str, reason: &str) {
    client.say(line).await.unwrap();
    let said = |s: &Seen| matches!(s, Seen::Message(m) if m.contains(reason));
    let got = seen_until(client, |_, got| got.iter().any(said)).await;
    assert!(got.iter().any(said), "{got:?}");
    assert!(lists(&got).is_empty(), "{got:?}");
    no_words(client, 300).await;
}

#[tokio::test]
async fn each_plugin_changes_its_own_words_and_they_go_when_it_stops() {
    let dir = only("test:emotes").toggle("test:channels", true);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 100).await;

    has(
        &mut ann,
        "emotes add :wave: :shrug:",
        &[":shrug:", ":wave:"],
    )
    .await;
    has(
        &mut ann,
        "channels add #trade :wave:",
        &["#trade", ":shrug:", ":wave:"],
    )
    .await;
    // The other plugin still has `:wave:`.
    has(
        &mut ann,
        "emotes remove :wave: :shrug:",
        &["#trade", ":wave:"],
    )
    .await;
    has(&mut ann, "emotes set :nod:", &["#trade", ":nod:", ":wave:"]).await;
    has(&mut ann, "channels set", &[":nod:"]).await;

    let long = "x".repeat(65);
    refused(
        &mut ann,
        &format!("emotes add fine {long}"),
        "1 to 64 characters",
    )
    .await;
    refused(&mut ann, "emotes full", "at most 1024 chat words").await;
    has(&mut ann, "emotes add @Bob", &[":nod:", "@Bob"]).await;
    no_words(&mut bob, 100).await;

    // Without their package, the next reload removes the plugins.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let got = seen_until(&mut ann, |_, got| {
        lists(got).last().is_some_and(Vec::is_empty)
    })
    .await;
    assert_eq!(lists(&got).last(), Some(&Vec::new()));
    instance.shutdown().await;
}
