//! `/version`, as a player, the console and RCON read it.

use crate::common;

use common::lists::{Lists, offline, run};
use common::logs;
use common::rcon;
use common::worlds::{join, message, seen};
use orewyn::tools::testclient::Seen;

/// The commit of this checkout, which the instance under test is built from.
fn head() -> String {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[tokio::test]
async fn version_answers_any_player_the_console_and_rcon() {
    let expected = [
        "Minecraft version: 26.4.1".to_owned(),
        format!("Orewyn version: {}", env!("CARGO_PKG_VERSION")),
        format!("Orewyn commit: {}", head()),
    ];
    let lines = expected.each_ref().map(String::as_str);
    let lists = Lists::new("version-command");
    let instance = common::start(&offline(&lists, rcon::CONFIG)).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut bob, 400).await;

    let mut got = run(&mut bob, "version").await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    assert_eq!(got, lines.map(message));

    logs::capture();
    instance.command("version");
    // RCON is answered after the console's command ran.
    let mut admin = rcon::logged_in(&instance).await;
    assert_eq!(admin.run("version").await, lines.join("\n"));
    for line in lines {
        assert!(logs::has_line(&["orewyn::console", line]), "{line}");
    }
    instance.shutdown().await;
}
