//! Chat that waits for a plugin with `hold`
//! ([ADR-3216](../../../../../docs/adr/ADR-3216-chat-waits-for-a-plugin-that-holds-it.md)).

use std::time::{Duration, Instant};

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::clients::only;
use crate::common::plugins;
use crate::common::worlds::{TWO_WORLDS, join, seen};

/// The messages that `client` reads up to `last`, which must arrive: a line
/// that a plugin always fails on is given up after 30 tries, a second apart.
async fn hears(client: &mut TestClient, last: &str) -> Vec<String> {
    let started = Instant::now();
    let mut lines = Vec::new();
    while lines.last().is_none_or(|line| line != last) {
        assert!(
            started.elapsed() < Duration::from_secs(90),
            "no {last:?} after {lines:?}"
        );
        if let Some(Seen::Message(said)) = client.next_seen(Duration::from_secs(1)).await.unwrap() {
            lines.push(said);
        }
    }
    lines
}

/// The plugin traps on `crash`, far more often than would pause a plugin.
#[tokio::test(flavor = "multi_thread")]
async fn lines_wait_in_order_for_a_plugin_that_holds_chat() {
    let dir = only("test:chat-held");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 800).await;
    seen(&mut bob, 800).await;

    ann.say("crash").await.unwrap();
    hears(&mut ann, "Your message is waiting and will be sent soon").await;
    bob.say("later").await.unwrap();
    hears(&mut bob, "Your message is waiting and will be sent soon").await;

    // Nobody reads the line that waits, and the one behind it follows once the
    // first is given up, through the plugin, which still runs. Both clients
    // are read at once, so that each keeps answering the instance.
    let last = "[gold][Bob] later";
    let (to_ann, to_bob) = tokio::join!(hears(&mut ann, last), hears(&mut bob, last));
    assert_eq!(to_ann, ["Your message was not sent", last]);
    assert_eq!(to_bob, [last]);
    instance.shutdown().await;
}
