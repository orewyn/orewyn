//! The schema of the management protocol against the report of the vanilla
//! server, `json-rpc-api-schema.json`.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeSet;

use serde_json::Value;

use crate::common::management::connect;
use crate::management::{start, table};

/// What vanilla serves and orewyn does not. The operations guide lists each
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
    let theirs = vanilla["methods"].as_array().unwrap();
    for method in ours["methods"].as_array().unwrap() {
        assert!(theirs.contains(method), "not as vanilla: {method}");
    }
    for (name, schema) in ours["components"]["schemas"].as_object().unwrap() {
        assert_eq!(schema, &vanilla["components"]["schemas"][name], "{name}");
    }
    instance.shutdown().await;
}
