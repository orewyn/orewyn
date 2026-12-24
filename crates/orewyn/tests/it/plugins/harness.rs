//! The test harness itself: a plugin directory outlasts the `Dir` that staged it.

use crate::common;

use std::time::Duration;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn an_instance_keeps_the_plugins_of_a_dropped_directory() {
    let instance = plugins::start(&only("test:operator", ""), TWO_WORLDS).await;
    // Longer than the reload watcher's poll and debounce.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let seen = ann.next_seen(Duration::from_secs(2)).await.unwrap();
    assert_eq!(seen, Some(Seen::Message("operator level 0".into())));
    instance.shutdown().await;
}
