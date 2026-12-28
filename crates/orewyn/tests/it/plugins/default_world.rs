//! A plugin asks which world the config makes the default one.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::plugins;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_plugin_reads_the_default_world_that_the_config_names() {
    let dir = plugins::package_of("orewyn_test_world_settings");
    let config = plugins::config(
        &dir,
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n",
    );
    let instance = Instance::start(&config).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("defaultworld").await.unwrap();
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let seen = ann.next_seen(Duration::from_millis(500)).await.unwrap();
        if matches!(&seen, Some(Seen::Message(m)) if m.contains("default orewyn:lobby")) {
            break;
        }
        assert!(tokio::time::Instant::now() < until, "no answer");
    }
    instance.shutdown().await;
}
