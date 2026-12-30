//! A plugin takes the name of a command that operates the instance, and lists the commands
//! that a sender can run, as a `help` shows them.

use crate::common;

use common::plugins;
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message, seen, until};
use orewyn::tools::testclient::TestClient;

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

#[tokio::test]
async fn a_plugin_takes_stop_and_lists_what_each_sender_may_run() {
    let extra = format!("{TWO_WORLDS}{RCON}");
    let instance = plugins::start(&plugins::package_of("orewyn_test_help"), &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 500).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    // The plugin's `stop` replaces the built-in one, and the instance goes on.
    assert_eq!(admin.run("stop").await, "not stopping");
    for (line, told) in [
        ("guide stop", "/stop  [] Stops nothing"),
        // Of another plugin, at the console's level.
        ("guide vault", "/vault open [] Opens the vault"),
        // A way that needs a player is not for the console.
        ("guide peek", "no such command"),
    ] {
        assert_eq!(admin.run(line).await, told, "{line}");
    }
    // And built in.
    assert!(admin.run("guide version").await.starts_with("/version "));

    // A player with no level gets their own list.
    for (line, told) in [
        ("guide peek", "/peek  [] Looks at the vault"),
        ("guide vault", "no such command"),
    ] {
        ann.command(line).await.unwrap();
        let wanted = message(told);
        let read = async |c: &mut TestClient, time| c.seen_for(time).await;
        let heard = until(&mut ann, read, |got| got.contains(&wanted)).await;
        assert!(heard.contains(&wanted), "{line}: {heard:?}");
    }
    instance.shutdown().await;
}
