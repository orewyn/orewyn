//! A permission plugin's entry for `orewyn:command.instance` decides whether a player of a
//! proxy sees and runs `/instance`
//! ([ADR-3548](../../../../docs/adr/ADR-3548-a-game-instance-tells-the-proxy-who-may-run-its-commands.md)).

use orewyn::tools::testclient::{Seen, TestClient};

use super::messages::cluster_with;
use super::play::join;
use super::switch::ask;
use crate::common::answers::until_client;
use crate::common::lists::{Lists, may, offline, told};
use crate::common::packages::packages_of;
use crate::common::worlds::message;

/// Runs `line` and waits for the permission plugin's answer.
async fn set(ann: &mut TestClient, line: &str) {
    let wanted = "set orewyn:command.instance";
    let got = told(ann, line, wanted).await;
    assert!(got.contains(&message(wanted)), "{got:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permission_plugin_decides_who_of_a_proxy_may_run_instance() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("instance-permits");
    let packages = packages_of(&["orewyn_test_permits"]);
    // A game instance gets its plugins and their approvals in dotted keys of its top level.
    let approved = r#"["host:clients/read", "host:commands/run", "host:display/write",
        "host:permissions/read", "host:permissions/write", "host:players/read",
        "host:schedule/timers"]"#;
    let plugins = format!(
        "plugins.dir = {:?}\nplugins.cache-dir = \"\"\n\
         plugins.\"test:permits\".permissions.approved = {}\n",
        packages.path.display().to_string(),
        approved.replace('\n', " ")
    );
    let permitting = offline(&ops, &plugins);
    let bare = offline(&ops, "");
    let (games, proxy) = cluster_with(dir.path(), &[&permitting, &bare], &ops.toml()).await;
    // `Ann` is an operator, `Bob` is not.
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    until_client(&mut ann, |c| may(c, "instance ") && may(c, "permit ")).await;
    assert!(!may(&bob, "instance "));

    set(&mut ann, "permit Bob orewyn:command.instance").await;
    until_client(&mut bob, |c| may(c, "instance ")).await;
    set(&mut ann, "forbid Ann orewyn:command.instance").await;
    until_client(&mut ann, |c| !may(c, "instance ")).await;
    let got = told(&mut ann, "instance game-2", "Unknown or incomplete").await;
    let unknown = message("Unknown or incomplete command: instance");
    assert!(got.contains(&unknown), "{got:?}");

    // The plugin's word lasts as long as the stay on its instance.
    ask(&mut bob, "instance game-2", |seen| {
        *seen == Seen::Reconfigure
    })
    .await;
    bob.reconfigure().await.unwrap();
    until_client(&mut bob, |c| !may(c, "instance ")).await;

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
