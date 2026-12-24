//! A WebAssembly plugin that defines an event: it raises it, decides it, runs
//! the apply hook and reacts.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, pings, stage};
use common::status::wait_for;

const DEFINES: &str = r#"[queries.players]
read = ["host:player/profile"]
[events."test:defines/step"]
sets = ["count"]
react = true
[events.defines."test:defines/step".field.count]
type = "int"
min = 0
max = 1000
merge = "value"
kinds = ["set"]
timeout = "open"
"#;

#[tokio::test]
async fn a_webassembly_plugin_defines_raises_applies_and_reacts_to_its_event() {
    let manifest = pings("test:defines", &["motd"], &["host:players/read"], DEFINES);
    let dir = stage(&[("orewyn_test_behaviors", &[manifest])]);
    let instance = plugins::start(&dir, "").await;
    wait_for(&instance, "applied 6 reacted 6").await;
    instance.shutdown().await;
}
