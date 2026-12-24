//! `test:status`: one WebAssembly package with three plugins that
//! each change the server list.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::plugins;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::Value;

async fn status(instance: &orewyn::instance::Instance) -> Value {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()
}

#[tokio::test]
async fn the_server_list_package_changes_version_motd_favicon_and_sample() {
    let dir = plugins::status_package();
    let instance = plugins::start(&dir, "").await;
    assert_eq!(instance.load_report().loaded.len(), 3);
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let mut first = None;
    for _ in 0..40 {
        let s = status(&instance).await;
        if s["players"]["sample"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            first = Some(s);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let s = first.expect("the sample lists the player");
    let names: Vec<&str> = s["players"]["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"- Ann"), "{names:?}");
    assert!(s["version"]["name"].as_str().unwrap().contains("orewyn"));
    assert!(
        s["favicon"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let motds: Vec<String> = {
        let mut v = Vec::new();
        for _ in 0..4 {
            v.push(status(&instance).await["description"].to_string());
        }
        v
    };
    assert_ne!(motds[0], motds[1], "the MOTD animates");
    instance.shutdown().await;
}
