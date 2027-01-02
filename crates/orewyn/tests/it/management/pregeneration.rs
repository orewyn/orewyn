//! Pre-generation runs over the management protocol.

use std::time::Duration;

use serde_json::{Value, json};

use crate::common;
use crate::management::table;
use common::building::{start, world};
use common::management::{Client, connect};

const PROGRESS: &str = "orewyn:notification/pregeneration/progress";
const ENDED: &str = "orewyn:notification/pregeneration/ended";
const WORLD: &str = "orewyn:world";

/// Sends `request`, and returns its answer, keeping the notifications that come first.
async fn answer(client: &mut Client, request: Value, heard: &mut Vec<Value>) -> Value {
    client.send(&request.to_string()).await;
    loop {
        let got = client.recv().await;
        if got["id"] == request["id"] {
            return got;
        }
        heard.push(got);
    }
}

/// Calls `orewyn:pregeneration/<verb>`.
async fn call(client: &mut Client, verb: &str, param: Value, heard: &mut Vec<Value>) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 7,
        "method": format!("orewyn:pregeneration/{verb}"), "params": [param],
    });
    answer(client, request, heard).await
}

/// The parameter of the notification `method` that ends the run.
async fn ended(client: &mut Client, heard: &mut Vec<Value>) -> Value {
    // A debug build on a busy machine makes chunks slowly.
    let wait = async {
        loop {
            if let Some(end) = heard.iter().find(|n| n["method"] == ENDED) {
                return end["params"][0].clone();
            }
            heard.push(client.recv().await);
        }
    };
    let end = tokio::time::timeout(Duration::from_secs(300), wait).await;
    end.expect("the run ends")
}

#[tokio::test]
async fn a_run_is_started_paused_resumed_finished_and_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pregenerate.json");
    let world = world("creative", 0.5, Some(&dir.path().join("world")));
    let toml = format!("pregenerate-file = {file:?}\n{}{world}", table(""));
    let instance = start(&toml, "stone").await;
    let mut client = connect(instance.management_addr().expect("on")).await;
    let mut heard = Vec::new();

    for (run, why) in [
        (
            json!({ "world": "no:where", "radius": 16 }),
            "Unknown world",
        ),
        (
            json!({ "world": WORLD, "radius": 2_000_000 }),
            "radius is 1 to",
        ),
        (json!({ "world": WORLD }), "Give a radius"),
    ] {
        let got = call(&mut client, "start", run, &mut heard).await;
        let data = got["error"]["data"].as_str().unwrap_or_default();
        assert!(data.contains(why), "{got}");
    }

    let run = json!({ "world": WORLD, "radius": 320 });
    let got = call(&mut client, "start", run.clone(), &mut heard).await;
    assert_eq!(got["result"][0]["total"], 1681, "{got}");
    let got = call(&mut client, "start", run, &mut heard).await;
    let data = got["error"]["data"].as_str().unwrap_or_default();
    assert!(data.contains("cancel that run first"), "{got}");
    let got = call(&mut client, "pause", json!(WORLD), &mut heard).await;
    assert_eq!(got["result"][0]["paused"], true, "{got}");
    let list = json!({ "jsonrpc": "2.0", "id": 7, "method": "orewyn:pregeneration" });
    let listed = answer(&mut client, list, &mut heard).await;
    assert_eq!(listed["result"][0]["world"], WORLD, "{listed}");
    let got = call(&mut client, "resume", json!(WORLD), &mut heard).await;
    assert_eq!(got["result"][0]["paused"], false, "{got}");

    let end = ended(&mut client, &mut heard).await;
    assert_eq!(end["cancelled"], false, "{end}");
    assert_eq!(end["run"]["done"], 1681, "{end}");
    assert_eq!(end["run"]["missing"], 0, "{end}");
    assert!(heard.iter().any(|n| n["method"] == PROGRESS), "{heard:?}");

    heard.clear();
    let run = json!({ "world": WORLD, "radius": 320, "x": 5000, "z": 5000 });
    call(&mut client, "start", run, &mut heard).await;
    let got = call(&mut client, "cancel", json!(WORLD), &mut heard).await;
    assert_eq!(got["result"], json!([]), "{got}");
    assert_eq!(ended(&mut client, &mut heard).await["cancelled"], true);
    instance.shutdown().await;
}
