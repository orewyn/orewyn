//! The plugin profiler over the management protocol.

use serde_json::Value;

use crate::common;
use crate::management::table;
use common::management::{Client, connect};
use common::plugins::{self, pings, stage};
use orewyn::tools::testclient::TestClient;

async fn result(client: &mut Client, method: &str) -> Value {
    let answer = client.call(method).await;
    assert_eq!(answer.get("error"), None, "{method}: {answer}");
    answer["result"].clone()
}

async fn refusal(client: &mut Client, method: &str) -> String {
    let answer = client.call(method).await;
    answer["error"]["data"]
        .as_str()
        .expect("refused")
        .to_owned()
}

#[tokio::test]
async fn a_panel_profiles_a_plugin() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:slow", &["motd"], &[], "")],
    )]);
    let mut config = plugins::config(&dir, &table(""));
    // No load on the test machine may turn an answer into a trap.
    plugins::patient(&mut config);
    let instance = orewyn::instance::Instance::start(&config).await.unwrap();
    let mut client = connect(instance.management_addr().expect("on")).await;

    assert_eq!(result(&mut client, "orewyn:profiler").await, false);
    let why = refusal(&mut client, "orewyn:profiler/stop").await;
    assert_eq!(why, "The profiler is not running");
    assert_eq!(result(&mut client, "orewyn:profiler/start").await, true);
    assert_eq!(result(&mut client, "orewyn:profiler").await, true);
    let why = refusal(&mut client, "orewyn:profiler/start").await;
    assert_eq!(why, "The profiler is already running");
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.status().await.unwrap();

    let report = result(&mut client, "orewyn:profiler/stop").await;
    assert!(report["ticks"].is_u64(), "{report}");
    let rows = report["plugins"].as_array().expect("rows");
    let slow = rows.iter().find(|r| r["id"] == "test:slow").expect("a row");
    assert!(slow["calls"].as_u64() > Some(0), "{report}");
    assert!(slow["memoryBytes"].as_u64() > Some(0), "{report}");
    let total = slow["totalMicros"].as_u64().expect("total");
    assert!(slow["longestMicros"].as_u64() <= Some(total), "{report}");
    assert_eq!(slow["traps"], 0, "{report}");
    assert_eq!(result(&mut client, "orewyn:profiler").await, false);

    // A run that a command started is the same run.
    instance.command("profiler start");
    let why = refusal(&mut client, "orewyn:profiler/start").await;
    assert_eq!(why, "The profiler is already running");
    result(&mut client, "orewyn:profiler/stop").await;
    instance.shutdown().await;
}
