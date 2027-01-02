//! Backups over the management protocol.

use serde_json::{Value, json};

use crate::backups::folder;
use crate::common;
use crate::management::table;
use common::building::{start, world};
use common::management::{Client, connect};

/// The parameter of the next `orewyn:notification/backups/<kind>`.
async fn told(client: &mut Client, kind: &str) -> Value {
    let method = format!("orewyn:notification/backups/{kind}");
    loop {
        let got = client.recv().await;
        if got["method"] == method.as_str() {
            return got["params"][0].clone();
        }
    }
}

#[tokio::test]
async fn a_client_starts_a_backup_and_follows_it_to_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let world = world("creative", 0.5, Some(&dir.path().join("world")));
    let text = format!("{world}{}{}", folder(dir.path()), table(""));
    let instance = start(&text, "stone").await;
    let addr = instance.management_addr().expect("the protocol is on");
    let mut client = connect(addr).await;
    let mut watcher = connect(addr).await;
    let before = client.call("orewyn:backups").await["result"].clone();
    assert_eq!(
        before,
        json!({ "available": true, "running": false, "names": [] })
    );

    let started = client.call("orewyn:backups/start").await;
    assert_eq!(started["result"], true, "{started}");
    assert_eq!(told(&mut watcher, "started").await, Value::Null);
    let ended = told(&mut watcher, "ended").await;
    let name = ended["name"].as_str().expect("made").to_owned();

    let after = client.call("orewyn:backups").await["result"].clone();
    assert_eq!(after["running"], false, "{after}");
    assert_eq!(after["last"], json!({ "name": name }));
    assert_eq!(after["names"], json!([name]));
    instance.shutdown().await;
}
