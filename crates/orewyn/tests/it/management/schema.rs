//! The schema of the management protocol against the report of the vanilla
//! server, `json-rpc-api-schema.json`.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::common::management::connect;
use crate::management::{start, table};

/// What vanilla serves and Orewyn does not. The operations guide lists each
/// under the differences from vanilla, with the reason.
const NOT_SERVED: [&str; 4] = [
    "minecraft:notification/world/upgrade_failed",
    "minecraft:notification/world/upgrade_finished",
    "minecraft:notification/world/upgrade_progress",
    "minecraft:notification/world/upgrade_started",
];

fn vanilla_schema() -> Value {
    let file = format!(
        "{}/../../data/vanilla/{}/reports/json-rpc-api-schema.json",
        env!("CARGO_MANIFEST_DIR"),
        orewyn::protocol::VERSION_NAME,
    );
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("{file}: {e}; run `cargo xtask extract-data`"));
    serde_json::from_str(&text).unwrap()
}

fn names(schema: &Value) -> BTreeSet<&str> {
    let methods = schema["methods"].as_array().unwrap();
    methods.iter().filter_map(|m| m["name"].as_str()).collect()
}

#[tokio::test]
async fn every_method_and_notification_of_vanilla_is_served_as_vanillas() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    let ours = client.call("rpc.discover").await["result"].clone();
    let vanilla = vanilla_schema();
    assert_eq!(ours["openrpc"], vanilla["openrpc"]);
    assert_eq!(ours["info"], vanilla["info"]);
    let missing: Vec<&str> = names(&vanilla).difference(&names(&ours)).copied().collect();
    assert_eq!(missing, NOT_SERVED);
    // Orewyn's own methods are outside vanilla's report, and only they are.
    let own = |name: &str| name.starts_with("orewyn:");
    let theirs = vanilla["methods"].as_array().unwrap();
    for method in ours["methods"].as_array().unwrap() {
        if !own(method["name"].as_str().unwrap()) {
            assert!(theirs.contains(method), "not as vanilla: {method}");
        }
    }
    let added: Vec<&str> = names(&ours).into_iter().filter(|n| own(n)).collect();
    assert_eq!(
        added,
        [
            "orewyn:backups",
            "orewyn:backups/start",
            "orewyn:log/subscribe",
            "orewyn:log/unsubscribe",
            "orewyn:notification/backups/ended",
            "orewyn:notification/backups/started",
            "orewyn:notification/log/dropped",
            "orewyn:notification/log/line",
            "orewyn:notification/plugins/changed",
            "orewyn:notification/pregeneration/ended",
            "orewyn:notification/pregeneration/progress",
            "orewyn:notification/worlds/gamerules/updated",
            "orewyn:plugins",
            "orewyn:pregeneration",
            "orewyn:pregeneration/cancel",
            "orewyn:pregeneration/pause",
            "orewyn:pregeneration/resume",
            "orewyn:pregeneration/start",
            "orewyn:profiler",
            "orewyn:profiler/start",
            "orewyn:profiler/stop",
            "orewyn:worlds",
            "orewyn:worlds/gamerules",
            "orewyn:worlds/gamerules/update",
        ]
    );
    for (name, schema) in ours["components"]["schemas"].as_object().unwrap() {
        if !own(name) {
            assert_eq!(schema, &vanilla["components"]["schemas"][name], "{name}");
        }
    }
    instance.shutdown().await;
}
