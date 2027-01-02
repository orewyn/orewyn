//! The plugins and their state over the management protocol.

use serde_json::{Value, json};

use crate::common;
use crate::management::table;
use common::lists::run;
use common::management::{Client, connect};
use common::worlds::join;

const CHANGED: &str = "orewyn:notification/plugins/changed";

/// The next `orewyn:notification/plugins/changed`.
async fn changed(client: &mut Client) -> Value {
    loop {
        let got = client.recv().await;
        if got["method"] == CHANGED {
            return got["params"][0].clone();
        }
    }
}

#[tokio::test]
async fn the_plugins_are_listed_and_a_pause_is_told() {
    let dir = common::packages::packages_of(&[
        "orewyn_test_placeholders",
        "orewyn_test_placeholders_provider",
    ])
    .withhold("test:economy", "host:display/write");
    let extra = format!("{}{}", common::plugins::HANG_TRAP, table(""));
    let instance = common::plugins::start(&dir, &extra).await;
    let mut client = connect(instance.management_addr().expect("on")).await;

    let listed = client.call("orewyn:plugins").await["result"].clone();
    let economy = &listed[0];
    assert_eq!(economy["id"], "test:economy", "{listed}");
    assert_eq!(economy["version"], "0.1.0");
    assert_eq!(economy["state"], "off");
    assert_eq!(economy["permissions"], json!(["host:display/write"]));
    let why = economy["reason"].as_str().unwrap();
    assert!(why.contains("permissions not approved"), "{why}");
    assert_eq!(listed[1]["state"], "on", "{listed}");
    assert_eq!(listed[1].get("reason"), None);
    // Never without the namespace.
    let bare = client.call("plugins").await;
    assert_eq!(bare["error"]["code"], -32601, "{bare}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_traps_until_it_pauses_is_told() {
    let dir = common::packages::packages_of(&[
        "orewyn_test_placeholders",
        "orewyn_test_placeholders_provider",
    ]);
    let extra = format!("{}{}", common::plugins::HANG_TRAP, table(""));
    let instance = common::plugins::start(&dir, &extra).await;
    let mut client = connect(instance.management_addr().expect("on")).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    for _ in 0..3 {
        run(&mut ann, "boom").await;
    }
    let change = changed(&mut client).await;
    let paused = &change["plugins"][0];
    assert_eq!(paused["id"], "test:economy", "{change}");
    assert_eq!(paused["state"], "paused");
    assert_eq!(paused["reason"], "3 traps");
    // The pause ends, and that is told too.
    let change = changed(&mut client).await;
    assert_eq!(change["plugins"][0]["state"], "on", "{change}");
    instance.shutdown().await;
}
