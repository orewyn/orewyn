//! `host:profiles`: a plugin looks up players who are not online and reads the skin of one
//! who is (`cargo xtask plugins` builds the plugin).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, Other, StubSessionService, TestClient};

use crate::common;
use common::lists::run;
use common::movement::PATIENCE;
use common::worlds::{message, others_until, seen};

const NOTCH: Uuid = Uuid::from_u128(0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5);

/// Runs a command and waits for the line of chat that the plugin answers with.
async fn ask(client: &mut TestClient, command: &str, answer: &str) {
    let mut all = run(client, command).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !all.contains(&message(answer)) {
        let late = tokio::time::Instant::now() >= deadline;
        assert!(
            !late,
            "`{command}` was not answered with `{answer}`: {all:?}"
        );
        all.extend(seen(client, 100).await);
    }
}

/// The skin of the NPC that the client is shown after a command.
async fn npc_skin(client: &mut TestClient, command: &str) -> Option<(String, Option<String>)> {
    client.command(command).await.unwrap();
    let notch = |o: &Other| matches!(o, Other::Listed { name: Some(name), .. } if name == "Notch");
    let shown = others_until(client, |shown| shown.iter().any(notch)).await;
    shown.into_iter().find(notch).and_then(|o| match o {
        Other::Listed { skin, .. } => skin,
        _ => None,
    })
}

#[tokio::test]
async fn an_npc_wears_the_skin_of_a_looked_up_player() {
    let stub = StubSessionService::start().await.unwrap();
    stub.register("Notch", NOTCH);
    let dir = common::packages::package_of("orewyn_test_profiles");
    let toml = format!(
        "online-mode = false\nservices-discovery-url = {:?}\n",
        stub.discovery_url(),
    );
    let instance = common::plugins::start(&dir, &toml).await;
    let mut ann = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        ann.login("Ann", |_, _| ()).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    ann.configure(None).await.unwrap();
    ann.join().await.unwrap();

    let found = format!("found Notch {NOTCH}");
    assert_eq!(
        npc_skin(&mut ann, "wear notch").await,
        Some(("e30=".to_owned(), Some("c2ln".to_owned())))
    );
    ask(&mut ann, "wear notch", &found).await;
    ask(&mut ann, "wear Nobody", "unknown").await;
    // Offline mode: no account, so no skin of one's own.
    ask(&mut ann, "mine", "no skin").await;

    // A repeat needs no service; anything new says that it did not answer.
    stub.set_down(true);
    ask(&mut ann, "wear Notch", &found).await;
    ask(
        &mut ann,
        "wear Herobrine",
        "the profile service did not answer",
    )
    .await;
    ask(
        &mut ann,
        "wear not-a-name",
        "a player name is 1 to 16 ASCII letters, digits or `_`",
    )
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_is_online_shows_the_skin_they_joined_with() {
    let stub = StubSessionService::start().await.unwrap();
    stub.register("Notch", NOTCH);
    let dir = common::packages::package_of("orewyn_test_profiles");
    let toml = format!(
        "services-discovery-url = {:?}\nuser-cache-file = {:?}\n",
        stub.discovery_url(),
        common::user_cache(),
    );
    let instance = common::plugins::start(&dir, &toml).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client
        .login("Notch", |name, server_id| {
            stub.join(name, server_id, NOTCH);
        })
        .await
        .unwrap();
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    ask(&mut client, "mine", "skin e30= c2ln").await;
    ask(
        &mut client,
        &format!("whois {}", NOTCH.simple()),
        &format!("found Notch {NOTCH}"),
    )
    .await;
    instance.shutdown().await;
}
