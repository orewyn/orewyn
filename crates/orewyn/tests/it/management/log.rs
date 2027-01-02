//! Following the log, against the binary: only it starts the log of a process.

use std::net::SocketAddr;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};

use crate::common::management::{Client, SECRET, connect};
use crate::common::plugins::{Dir, config_text, package_of};
use crate::common::{clock, ports};
use crate::log_files::command;
use crate::management::table;

const SUBSCRIBE: &str = "orewyn:log/subscribe";
const LINE: &str = "orewyn:notification/log/line";
const DROPPED: &str = "orewyn:notification/log/dropped";

/// Every line of the instance, and those of the libraries that send to a client.
const LEVELS: &str = "info,tungstenite=trace,tokio_tungstenite=trace";

/// A started instance with a plugin that logs what
/// `views <word>` says, and its console.
async fn started(dir: &std::path::Path) -> (Child, ChildStdin, SocketAddr, Dir) {
    let address = ports::reserved();
    let plugins = package_of("orewyn_test_views");
    let management = table("").replace("port = 0", &format!("port = {}", address.port()));
    let toml = format!("{}\n{management}", config_text(&plugins, ""));
    let mut child = command(dir, &toml).env("RUST_LOG", LEVELS).spawn().unwrap();
    let mut printed = BufReader::new(child.stdout.take().unwrap()).lines();
    let console = child.stdin.take().unwrap();
    let listening = async {
        while let Some(line) = printed.next_line().await.unwrap() {
            if line.contains("management protocol listening") {
                return;
            }
        }
        panic!("the instance ended");
    };
    tokio::time::timeout(Duration::from_mins(1), listening)
        .await
        .expect("listening");
    // Nobody else reads the pipe, and a full one would hold up the log.
    tokio::spawn(async move { while let Ok(Some(_)) = printed.next_line().await {} });
    let mut client = connect(address).await;
    let ready = async {
        while client.call("server/status").await["result"]["started"] != true {
            clock::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_mins(1), ready)
        .await
        .expect("started");
    // The instance watches the folder, which goes when `plugins` is dropped.
    (child, console, address, plugins)
}

async fn subscribe(client: &mut Client, filter: Value) {
    let answer = client.call_with(SUBSCRIBE, filter).await;
    assert_eq!(answer["result"], true, "{answer}");
}

/// The next line whose message holds `text`, and every notification before it.
async fn until(client: &mut Client, text: &str) -> (Value, Vec<Value>) {
    let mut before = Vec::new();
    let found = async {
        loop {
            let got = client.recv().await;
            let line = &got["params"][0];
            if got["method"] == LINE && line.to_string().contains(text) {
                return line.clone();
            }
            before.push(got);
        }
    };
    let line = tokio::time::timeout(Duration::from_secs(30), found)
        .await
        .unwrap_or_else(|_| panic!("no line with {text}"));
    (line, before)
}

#[tokio::test]
async fn a_client_follows_the_log_of_one_plugin_and_of_the_instance() {
    let dir = tempfile::tempdir().unwrap();
    let (mut child, mut console, address, _plugins) = started(dir.path()).await;
    let mut plugin = connect(address).await;
    let mut all = connect(address).await;
    let filter = json!({ "level": "info", "plugin": "test:views" });
    subscribe(&mut plugin, filter).await;
    subscribe(&mut all, json!({ "level": "trace" })).await;
    let secret = format!("{SECRET}@203.0.113.7\nviews look\n");
    console.write_all(secret.as_bytes()).await.unwrap();

    // Its follower gets the plugin's line, and no line that names no plugin.
    let (line, before) = until(&mut plugin, "look:").await;
    for told in &before {
        let id = &told["params"][0]["attributes"]["plugin.id"];
        assert_eq!(id, "test:views", "{told}");
    }
    assert_eq!(line["attributes"]["plugin.id"], "test:views", "{line}");
    assert_eq!(line["level"], "info");
    assert_eq!(line["target"], "orewyn::plugin");
    assert!(line["time"].as_str().unwrap().starts_with('2'));

    let (_, before) = until(&mut all, "look:").await;
    let told = json!(before).to_string();
    assert!(
        told.contains("<redacted>") && told.contains("<ip>"),
        "{told}"
    );
    assert!(!told.contains(SECRET) && !told.contains("203.0.113.7"));
    // Sending them makes no line: the log falls quiet.
    let mut more = 0;
    while tokio::time::timeout(Duration::from_secs(2), all.recv())
        .await
        .is_ok()
    {
        more += 1;
        assert!(more < 200, "the subscription feeds itself");
    }
    let ended = all.call("orewyn:log/unsubscribe").await;
    assert_eq!(ended["result"], true, "{ended}");
    let again = all.call("orewyn:log/unsubscribe").await;
    assert_eq!(again["result"], false, "{again}");
    let wrong = all.call_with(SUBSCRIBE, json!({ "level": "loud" })).await;
    assert_eq!(wrong["error"]["code"], -32602, "{wrong}");
    console.write_all(b"stop\n").await.unwrap();
    child.wait().await.unwrap();
}

#[tokio::test]
async fn a_client_that_reads_too_slowly_is_told_how_many_lines_it_missed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut child, mut console, address, _plugins) = started(dir.path()).await;
    let mut slow = connect(address).await;
    subscribe(&mut slow, json!({ "level": "info" })).await;
    // Far more than the sockets and the queue hold.
    let long = format!("{}\n", "x".repeat(4000)).repeat(4000);
    console.write_all(long.as_bytes()).await.unwrap();
    console.write_all(b"views look\n").await.unwrap();
    // The instance goes on while the client reads nothing.
    let mut other = connect(address).await;
    assert_eq!(other.call("server/status").await["result"]["started"], true);

    let missed = async {
        loop {
            let got = slow.recv().await;
            if got["method"] == DROPPED {
                return got["params"][0].as_u64().unwrap();
            }
        }
    };
    let missed = tokio::time::timeout(Duration::from_secs(30), missed);
    assert!(missed.await.expect("told") > 0);
    console.write_all(b"stop\n").await.unwrap();
    child.wait().await.unwrap();
}
