//! An admin edits the config file while the instance runs
//! ([ADR-3751](../../../../../docs/adr/ADR-3751-changed-config-keys-apply-while-running.md)).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader, Lines};
use tokio::process::ChildStdout;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common;
use crate::common::plugins::{config_text, stage};
use crate::log_files::spawn;
use crate::management::state::result;
use crate::management::table;
use common::management::connect;

const FAST: &str = "[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\n";

async fn server_list(addr: SocketAddr) -> Value {
    let mut client = TestClient::connect(addr).await.unwrap();
    client.status().await.unwrap()
}

/// Pings until the server list shows `motd` and, with `max`, that player limit. The keys of
/// one edit apply one after another, so both are waited for.
async fn listed(addr: SocketAddr, motd: &str, max: u32) {
    tokio::time::timeout(Duration::from_mins(1), async {
        loop {
            let status = server_list(addr).await;
            if status["description"].to_string().contains(motd)
                && status["players"]["max"] == json!(max)
            {
                return;
            }
            common::clock::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the server list never showed {motd:?} and {max}"));
}

/// The next printed line that holds every part; `before` keeps the ones passed over.
async fn printed(
    lines: &mut Lines<BufReader<ChildStdout>>,
    before: &mut String,
    parts: &[&str],
) -> String {
    tokio::time::timeout(Duration::from_mins(1), async {
        loop {
            let line = lines.next_line().await.unwrap().expect("the instance runs");
            if parts.iter().all(|p| line.contains(p)) {
                return line;
            }
            before.push_str(&line);
            before.push('\n');
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no line with {parts:?} after:\n{before}"))
}

/// Replaces the file at once, as editors do.
fn edit(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

#[tokio::test]
async fn an_edit_of_the_file_changes_the_server_list_and_the_log_level() {
    let dir = tempfile::tempdir().unwrap();
    let base = config_text(&stage(&[]), FAST);
    let toml = |head: &str, level: &str| format!("{head}{base}[log]\nlevel = \"{level}\"\n");
    let mut child = spawn(dir.path(), &toml("motd = \"before\"\n", "info"));
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut seen = String::new();
    let listening = printed(&mut lines, &mut seen, &["msg=listening ", "server.port="]).await;
    let port = listening.split_once("server.port=").unwrap().1;
    let port: u16 = port.split_whitespace().next().unwrap().parse().unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    listed(addr, "before", 20).await;
    let config: PathBuf = dir.path().join("orewyn.toml");

    let head = "motd = \"after\"\nmax-players = 7\n";
    edit(&config, &toml(head, "warn"));
    listed(addr, "after", 7).await;

    // At `warn`, an applied key is not told any more, and one that needs a restart is.
    // Read up to the last line of that edit, which is still in the pipe.
    printed(&mut lines, &mut seen, &["was applied", "key=max-players"]).await;
    seen.clear();
    edit(
        &config,
        &toml(
            "motd = \"quiet\"\nmax-players = 7\nlogin-timeout-ms = 40000\n",
            "warn",
        ),
    );
    listed(addr, "quiet", 7).await;
    let restart = ["needs a restart", "minecraft.config.key=login-timeout-ms"];
    printed(&mut lines, &mut seen, &restart).await;
    assert!(!seen.contains("key=motd"), "{seen}");

    edit(&config, &toml("motd = 7\n", "warn"));
    printed(
        &mut lines,
        &mut seen,
        &["the changed config file is not applied"],
    )
    .await;
    listed(addr, "quiet", 7).await;

    edit(&config, &toml(head, "info"));
    printed(&mut lines, &mut seen, &["was applied", "key=log.level"]).await;
    listed(addr, "after", 7).await;
}

#[tokio::test]
async fn a_value_set_over_the_protocol_stays_until_its_key_changes() {
    let dir = common::scene::add(stage(&[]));
    let file = dir.path.join("orewyn.toml");
    let head = |keys: &str| config_text(&dir, &format!("{keys}{}", table("")));
    std::fs::write(&file, head(FAST)).unwrap();
    let config = common::plugins::load(&file);
    let instance = Instance::start(&config)
        .await
        .inspect(common::clock::count_ticks)
        .unwrap();
    let mut client = connect(instance.management_addr().expect("the protocol is on")).await;
    let addr = instance.local_addr();
    result(&mut client, "serversettings/motd/set", json!("told")).await;
    listed(addr, "told", 20).await;

    let limit = format!("max-players = 7\n{FAST}");
    edit(&file, &head(&limit));
    listed(addr, "told", 7).await;

    edit(&file, &head(&format!("motd = \"filed\"\n{limit}")));
    listed(addr, "filed", 7).await;
    instance.shutdown().await;
}
