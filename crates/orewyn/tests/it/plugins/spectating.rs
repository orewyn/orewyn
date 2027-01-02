//! A plugin hears when a spectator's view begins and why it ends, and reads what the
//! spectator views through (`host:clients/read`).

use crate::common::scene;

use orewyn::tools::testclient::{Seen, TestClient};
use std::time::Duration;

use crate::common::building::start_plugins;
use crate::common::clients::only;
use crate::common::rcon::Rcon;
use crate::common::worlds::{join, seen_until};
use crate::mobs_hurt::{config, next, spawned};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

/// The next `count` things that the plugin tells `ann` of its views.
async fn heard(ann: &mut TestClient, count: usize) -> Vec<String> {
    let of = |got: &[Seen]| -> Vec<String> {
        got.iter()
            .filter_map(|s| match s {
                Seen::Message(text) if text.starts_with("view ") => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let got = seen_until(ann, |_, got| of(got).len() >= count).await;
    of(&got)
}

/// The UUID in a message that a view of it starts.
fn started(messages: &[String]) -> String {
    let last = messages.last().and_then(|m| m.strip_prefix("view starts "));
    last.unwrap_or_else(|| panic!("no start in {messages:?}"))
        .to_owned()
}

#[tokio::test]
async fn a_plugin_hears_when_a_view_starts_and_why_it_ends() {
    let settings = format!("{}{RCON}", config(None));
    // Held to the end: the instance reloads without its plugins when the folder goes.
    let dir = scene::add(only("test:commands").toggle("test:spectating", true));
    let instance = start_plugins(&dir, &settings).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;
    let wait = Duration::from_secs(30);
    assert!(ann.wait_for_chunks(25, wait).await.unwrap());
    scene::summon(&instance, "armor_stand", [2.5, 63.0, 0.5], "{Tags:[\"a\"]}");
    let summoned = next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let stand = spawned(&summoned, "armor_stand")[0];
    scene::summon(&instance, "armor_stand", [2.5, 63.0, 2.5], "{Tags:[\"b\"]}");
    next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let (a, b) = ("@e[tag=a]", "@e[tag=b]");

    // A plugin starts it.
    admin.run(&format!("watch Ann {a}")).await;
    let first = started(&heard(&mut ann, 1).await);
    let read = admin.run("viewing Ann").await;
    assert!(read.contains(&format!("viewing {first}")), "{read}");

    ann.sneak(true).await.unwrap();
    let sneaked = format!("view ends {first} Sneak");
    assert_eq!(heard(&mut ann, 1).await, [sneaked]);
    ann.sneak(false).await.unwrap();

    // A click of the spectator starts a view too.
    ann.spectate(stand).await.unwrap();
    assert_eq!(started(&heard(&mut ann, 1).await), first);

    // Another target ends the view of the first.
    admin.run(&format!("view Ann {b}")).await;
    let got = heard(&mut ann, 2).await;
    let second = started(&got);
    assert_eq!(got[0], format!("view ends {first} Switched"));

    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let teleported = format!("view ends {second} Teleport");
    assert_eq!(heard(&mut ann, 1).await, [teleported]);

    admin.run(&format!("view Ann {a}")).await;
    started(&heard(&mut ann, 1).await);
    scene::gamemode(&instance, "Ann", "survival");
    let changed = format!("view ends {first} GameMode");
    assert_eq!(heard(&mut ann, 1).await, [changed]);

    admin.run(&format!("watch Ann {a}")).await;
    started(&heard(&mut ann, 1).await);
    admin.run("unview Ann").await;
    let stopped = format!("view ends {first} Stopped");
    assert_eq!(heard(&mut ann, 1).await, [stopped]);
    let read = admin.run("viewing Ann").await;
    assert!(read.contains("viewing nothing"), "{read}");

    // A target that leaves the instance ends the view too.
    let (bob, _) = join(&instance, "Bob").await;
    admin.run("view Ann Bob").await;
    let third = started(&heard(&mut ann, 1).await);
    drop(bob);
    let left = format!("view ends {third} TargetLeft");
    assert_eq!(heard(&mut ann, 1).await, [left]);
    instance.shutdown().await;
}
