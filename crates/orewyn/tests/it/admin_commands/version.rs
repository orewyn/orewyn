//! `/version`, as a player, the console and RCON read it.

use crate::common;

use common::lists::{Lists, offline, run};
use common::logs;
use common::rcon;
use common::worlds::{join, message, seen};
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::auth::offline_uuid;

/// What vanilla 26.4.1 answers, with its build time written in UTC.
const LINES: [&str; 10] = [
    "Server version info:",
    "id = 26.4.1",
    "name = 26.4.1",
    "data = 5141",
    "series = main",
    "protocol = 779 (0x30b)",
    "build_time = Thu Dec 17 14:34:37 UTC 2026",
    "pack_resource = 104.0",
    "pack_data = 129.0",
    "stable = yes",
];

#[tokio::test]
async fn version_answers_an_operator_of_level_two_the_console_and_rcon() {
    let lists = Lists::new("version-command");
    let ann = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{ann}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let instance = common::start(&offline(&lists, rcon::CONFIG)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;

    let mut got = run(&mut ann, "version").await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    assert_eq!(got, LINES.map(message));
    let mut refused = run(&mut bob, "version").await;
    refused.retain(|s| matches!(s, Seen::Message(_)));
    assert!(!refused.contains(&message(LINES[0])), "{refused:?}");

    logs::capture();
    instance.command("version");
    // RCON is answered after the console's command ran.
    let mut admin = rcon::logged_in(&instance).await;
    assert_eq!(admin.run("version").await, LINES.join("\n"));
    for line in LINES {
        assert!(logs::has_line(&["orewyn::console", line]), "{line}");
    }
    instance.shutdown().await;
}
