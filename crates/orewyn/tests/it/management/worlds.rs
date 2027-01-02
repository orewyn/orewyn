//! The loaded worlds, and the game rules of a world that is not the default
//! one, over the management protocol.

use serde_json::{Value, json};

use crate::common;
use crate::common::clock::count_ticks;
use crate::management::state::result;
use crate::management::table;
use common::management::connect;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};

const DEFAULT: &str = "orewyn:world";
const OTHER: &str = "orewyn:other";
const RULE: &str = "minecraft:keep_inventory";

/// An instance with two worlds that share no save.
async fn two_worlds() -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         [worlds]\nview-distance = 2\ndefault = \"{DEFAULT}\"\n[worlds.\"{DEFAULT}\"]\ngenerator = \"test:flat\"\n\
         [worlds.\"{OTHER}\"]\ngenerator = \"test:flat\"\n{}",
        table("")
    );
    let config = Config::from_toml(&text).unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap()
}

fn value(rules: &Value) -> Value {
    let all = rules.as_array().unwrap();
    all.iter().find(|r| r["key"] == RULE).unwrap()["value"].clone()
}

#[tokio::test]
async fn a_rule_of_a_second_world_changes_and_the_default_keeps_its_own() {
    let instance = two_worlds().await;
    let mut client = connect(instance.management_addr().expect("on")).await;

    let worlds = client.call("orewyn:worlds").await["result"].clone();
    let ids: Vec<&str> = worlds
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [OTHER, DEFAULT], "{worlds}");
    let other = &worlds[0];
    assert_eq!(other["dimension"], "minecraft:overworld", "{other}");
    assert_eq!(other["players"], 0);
    assert_eq!(other["weather"], "clear");
    assert_eq!(other["difficulty"], "easy");
    assert!(other["loadedChunks"].is_u64(), "{other}");
    assert!(other["time"]["game"].is_u64(), "{other}");

    let param = json!({ "world": OTHER, "key": RULE, "value": true });
    let request = json!({
        "jsonrpc": "2.0", "method": "orewyn:worlds/gamerules/update",
        "params": [param], "id": 1,
    });
    client.send(&request.to_string()).await;
    // The answer and the notification, in either order. The default world's
    // own notification does not come.
    let (mut answer, mut told) = (None, None);
    while answer.is_none() || told.is_none() {
        let got = client.recv().await;
        assert_ne!(got["method"], "minecraft:notification/gamerules/updated");
        if got["method"] == "orewyn:notification/worlds/gamerules/updated" {
            told = Some(got["params"][0].clone());
        } else if got["id"] == 1 {
            answer = Some(got["result"].clone());
        }
    }
    let typed = json!({ "key": RULE, "type": "boolean", "value": true });
    assert_eq!(answer.unwrap(), typed);
    assert_eq!(
        told.unwrap(),
        json!({ "worlds": [OTHER], "gamerule": typed })
    );

    let method = "orewyn:worlds/gamerules";
    let read = client.call_with(method, json!(OTHER)).await;
    assert_eq!(value(&read["result"]), true, "{read}");
    let default = client.call("minecraft:gamerules").await["result"].clone();
    assert_eq!(value(&default), false);

    let refused = client.call_with(method, json!("orewyn:nowhere")).await;
    assert_eq!(refused["error"]["data"], "Unknown world: orewyn:nowhere");
    // The default world by name is the one of `minecraft:gamerules`.
    let param = json!({ "key": RULE, "value": true });
    result(&mut client, "gamerules/update", param).await;
    let read = client.call_with(method, json!(DEFAULT)).await;
    assert_eq!(value(&read["result"]), true, "{read}");
    instance.shutdown().await;
}
