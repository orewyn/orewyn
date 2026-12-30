//! The test harness itself: a plugin directory outlasts the `Dir` that staged it.

use crate::common;
use crate::common::clock;

use std::time::Duration;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, next_seen};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn an_instance_keeps_the_plugins_of_a_dropped_directory() {
    let instance = plugins::start(&only("test:operator"), TWO_WORLDS).await;
    // Longer than the reload watcher's poll and debounce.
    clock::sleep(Duration::from_secs(2)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let seen = next_seen(&mut ann).await;
    assert_eq!(seen, Seen::Message("operator level 0".into()));
    instance.shutdown().await;
}
