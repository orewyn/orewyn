//! A plugin's commands from standard input and RCON (milestone 0.2.4).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message, seen};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

#[tokio::test]
async fn rcon_runs_a_plugin_command_and_reads_its_answer() {
    for scope in SCOPES {
        let extra = format!("{TWO_WORLDS}{RCON}");
        let instance = plugins::start(&only("test:commands", scope), &extra).await;
        // A region copy runs only where a region is.
        let (mut ann, _) = join(&instance, "Ann").await;
        seen(&mut ann, 500).await;
        let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
        assert!(admin.login("eight888").await.unwrap());

        assert_eq!(admin.run("kit list").await, "list of kits", "{scope}");
        assert_eq!(admin.run("warp red").await, "warp red", "{scope}");
        // More than one line, and the error that the method returns.
        assert_eq!(
            admin.run("kit give Ann 2 true").await,
            "give 1 2 true\nnothing to give",
            "{scope}"
        );
        assert_eq!(
            admin.run("hello").await,
            "The command hello needs a player",
            "{scope}"
        );
        assert_eq!(
            admin.run("kit give Nobody 1 true").await,
            "No player was found",
            "{scope}"
        );
        // Nothing of it reaches a player, and the player's own still works.
        ann.command("kit list").await.unwrap();
        assert_eq!(seen(&mut ann, 500).await, [message("list of kits")]);

        let offered = instance.completer().complete("").await.unwrap().items;
        assert!(offered.contains(&"kit".to_owned()), "{offered:?}");
        assert!(!offered.contains(&"hello".to_owned()), "{offered:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_outside_the_default_world_still_gets_the_command() {
    let extra = format!("{TWO_WORLDS}{RCON}");
    let dir = only("test:commands", "").set("test:commands", "worlds = [\"orewyn:arena\"]");
    let instance = plugins::start(&dir, &extra).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    assert_eq!(admin.run("kit list").await, "list of kits");
    instance.shutdown().await;
}
