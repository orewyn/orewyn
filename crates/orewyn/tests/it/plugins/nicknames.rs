//! Nicknames of `host:players/nickname`: what others see of a player who has one
//! (ADR-3541). `cargo xtask plugins` builds the plugins.

use crate::common;

use common::plugins;
use common::worlds::{join, message, others_until, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The profile name of the last entry that added `who` to the list.
fn added(got: &[Other], who: Uuid) -> Option<&str> {
    got.iter().rev().find_map(|o| match o {
        Other::Listed { uuid, name, .. } if *uuid == who => name.as_deref(),
        _ => None,
    })
}

/// Whether `who` appeared after it got the profile name `name`.
fn appeared_as(got: &[Other], who: Uuid, name: &str) -> bool {
    let named = got.iter().position(
        |o| matches!(o, Other::Listed { uuid, name: Some(n), .. } if *uuid == who && n == name),
    );
    named.is_some_and(|at| {
        let later = got.get(at..).unwrap_or_default().iter();
        later
            .into_iter()
            .any(|o| matches!(o, Other::Spawned { uuid, .. } if *uuid == who))
    })
}

async fn sees_as(client: &mut TestClient, who: &str, name: &str) {
    let id = offline_uuid(who);
    let got = others_until(client, |got| appeared_as(got, id, name)).await;
    assert!(appeared_as(&got, id, name), "{who} as {name}: {got:?}");
}

async fn told(client: &mut TestClient, command: &str, answer: &str) {
    client.command(command).await.unwrap();
    let answer = message(answer);
    seen_until(client, |_, got| got.contains(&answer)).await;
}

async fn start(packages: &[&str]) -> (plugins::Dir, Instance) {
    let dir = common::packages::packages_of(packages);
    let instance = plugins::start(&dir, "").await;
    (dir, instance)
}

#[tokio::test]
async fn others_see_a_nickname_until_it_ends() {
    let (dir, instance) = start(&["orewyn_test_nick", "orewyn_test_scoreboard"]).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    sees_as(&mut ann, "Bob", "Bob").await;
    ann.command("muster").await.unwrap();
    let mustered = Seen::TeamJoined("team_red".into(), vec!["Bob".into()]);
    seen_until(&mut ann, |_, got| got.contains(&mustered)).await;

    told(&mut bob, "nick Robert", "You are now Robert.").await;
    // The client gets the new profile, the player again, and the team under the name.
    let left = Other::Teamed(Box::new(Seen::TeamLeft(
        "team_red".into(),
        vec!["Bob".into()],
    )));
    let moved = Other::Teamed(Box::new(Seen::TeamJoined(
        "team_red".into(),
        vec!["Robert".into()],
    )));
    let id = offline_uuid("Bob");
    let renamed = |got: &[Other]| got.contains(&moved) && appeared_as(got, id, "Robert");
    let got = others_until(&mut ann, renamed).await;
    assert!(renamed(&got) && got.contains(&left), "{got:?}");
    told(&mut ann, "whois Bob", "Bob: Robert").await;

    // One who joins later gets the nickname and the team under it.
    let (mut carl, _) = join(&instance, "Carl").await;
    sees_as(&mut carl, "Bob", "Robert").await;

    told(
        &mut ann,
        "nick robert",
        "another player who is online has this name",
    )
    .await;
    told(
        &mut ann,
        "nick carl",
        "another player who is online has this name",
    )
    .await;
    told(
        &mut ann,
        "nick abcdefghijklmnopq",
        "a nickname is 1 to 16 visible ASCII characters",
    )
    .await;

    bob.command("unnick").await.unwrap();
    sees_as(&mut ann, "Bob", "Bob").await;
    told(&mut bob, "nick Robert", "You are now Robert.").await;
    sees_as(&mut ann, "Bob", "Robert").await;

    // Without its package, the next reload removes the plugin and its nicknames.
    std::fs::remove_file(dir.path.join("orewyn_test_nick.wasm")).unwrap();
    sees_as(&mut ann, "Bob", "Bob").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn one_who_joins_with_a_nickname_as_account_name_takes_it() {
    let (_dir, instance) = start(&["orewyn_test_nick"]).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    told(&mut bob, "nick Dora", "You are now Dora.").await;
    sees_as(&mut ann, "Bob", "Dora").await;

    let (_dora, _) = join(&instance, "Dora").await;
    let (bobs, doras) = (offline_uuid("Bob"), offline_uuid("Dora"));
    let renamed =
        |got: &[Other]| added(got, bobs) == Some("Bob") && added(got, doras) == Some("Dora");
    let got = others_until(&mut ann, renamed).await;
    assert!(renamed(&got), "{got:?}");
    told(&mut ann, "whois Bob", "Bob: none").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_death_message_uses_the_nickname() {
    let (_dir, instance) = start(&["orewyn_test_nick", "orewyn_test_scoreboard"]).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    told(&mut bob, "nick Robert", "You are now Robert.").await;
    bob.command("slay").await.unwrap();
    let told_of =
        |s: &Seen| matches!(s, Seen::Message(m) if m.contains("death.") && m.contains("Robert"));
    seen_until(&mut ann, |_, got| got.iter().any(told_of)).await;
    instance.shutdown().await;
}
