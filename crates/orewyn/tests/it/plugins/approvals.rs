//! A plugin whose permissions the config does not approve stays off, and the lines that the
//! instance prints approve it ([ADR-0307](../../../../../docs/adr/ADR-0307-approve-plugin-permissions-one-by-one.md)).

use crate::common::clock::count_ticks;
use std::process::Command;

use crate::common;

use common::plugins::{self, pings, stage};
use orewyn::config::Config;
use orewyn::instance::Instance;

#[tokio::test]
async fn the_printed_lines_approve_a_refused_plugin() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:motd", &["motd"], &[], "")],
    )]);
    // The config that an admin has before they approve anything.
    let text = plugins::config_text(&dir, "");
    let (before, _) = text.split_once("[plugins.\"test:motd\"]").unwrap();
    let file = dir.path.join("orewyn.toml");
    std::fs::write(&file, before).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .args(["--check-plugins", "--config"])
        .arg(&file)
        .output()
        .unwrap();
    let printed = String::from_utf8(out.stderr).unwrap();
    let lines: Vec<&str> = printed
        .lines()
        .skip_while(|l| !l.starts_with("# Add to orewyn.toml"))
        .take(3)
        .collect();
    assert_eq!(
        lines[1..],
        [
            "[plugins.\"test:motd\"]",
            "permissions.approved = [\"host:log/write\"]"
        ],
        "{printed}"
    );

    let refused = Instance::start(&Config::from_toml(before).unwrap())
        .await
        .inspect(count_ticks)
        .unwrap();
    assert!(refused.load_report().loaded.is_empty());
    refused.shutdown().await;

    let approved = format!("{before}\n{}\n", lines.join("\n"));
    let instance = Instance::start(&Config::from_toml(&approved).unwrap())
        .await
        .inspect(count_ticks)
        .unwrap();
    assert_eq!(instance.load_report().loaded, ["test:motd"]);
    instance.shutdown().await;
}
