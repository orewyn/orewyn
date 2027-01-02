//! Skins of `host:players/skin`: what others see of a player who has one (ADR-3723).
//! `cargo xtask plugins` builds the plugins.

use crate::common;

use common::plugins;
use common::worlds::{message, others_until, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, Other, StubSessionService, TestClient};

const ANN: Uuid = Uuid::from_u128(0x1111_1111_1111_4111_8111_1111_1111_1111);
const BOB: Uuid = Uuid::from_u128(0x2222_2222_2222_4222_8222_2222_2222_2222);
const CARL: Uuid = Uuid::from_u128(0x3333_3333_3333_4333_8333_3333_3333_3333);

/// The skin that the stub signs for every player, and the one of the plugin.
const OWN: &str = "e30=";
const UNIFORM: &str = "c2tpbg==";

/// Whether `who` appeared after it got the profile name `name` and the skin `skin`.
fn appeared(got: &[Other], who: Uuid, name: &str, skin: &str) -> bool {
    let listed = got.iter().rposition(|o| {
        matches!(o, Other::Listed { uuid, name: Some(n), skin: Some((s, Some(_))), .. }
            if *uuid == who && n == name && s == skin)
    });
    listed.is_some_and(|at| {
        let mut later = got.iter().skip(at);
        later.any(|o| matches!(o, Other::Spawned { uuid, .. } if *uuid == who))
    })
}

async fn sees(client: &mut TestClient, name: &str, skin: &str) {
    let got = others_until(client, |got| appeared(got, BOB, name, skin)).await;
    assert!(appeared(&got, BOB, name, skin), "{name} in {skin}: {got:?}");
}

async fn told(client: &mut TestClient, command: &str, answer: &str) {
    client.command(command).await.unwrap();
    let answer = message(answer);
    seen_until(client, |_, got| got.contains(&answer)).await;
}

async fn join(instance: &Instance, stub: &StubSessionService, name: &str, id: Uuid) -> TestClient {
    stub.register(name, id);
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client
        .login(name, |name, server_id| stub.join(name, server_id, id))
        .await
        .unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

#[tokio::test]
async fn others_see_a_given_skin_until_it_ends() {
    let stub = StubSessionService::start().await.unwrap();
    let dir = common::packages::packages_of(&["orewyn_test_nick"]);
    let services = format!("services-discovery-url = {:?}\n", stub.discovery_url());
    let instance = plugins::start(&dir, &services).await;
    let mut ann = join(&instance, &stub, "Ann", ANN).await;
    let mut bob = join(&instance, &stub, "Bob", BOB).await;
    sees(&mut ann, "Bob", OWN).await;

    told(&mut bob, "skin", "Changed.").await;
    sees(&mut ann, "Bob", UNIFORM).await;
    // A nickname and a skin go together, and each ends on its own.
    told(&mut bob, "nick Robert", "You are now Robert.").await;
    sees(&mut ann, "Robert", UNIFORM).await;

    // One who joins later gets both.
    let mut carl = join(&instance, &stub, "Carl", CARL).await;
    sees(&mut carl, "Robert", UNIFORM).await;

    told(
        &mut bob,
        "badskin",
        "a skin has a value and a signature, or neither",
    )
    .await;
    told(&mut bob, "unskin", "Changed.").await;
    sees(&mut ann, "Robert", OWN).await;
    bob.command("unnick").await.unwrap();
    sees(&mut ann, "Bob", OWN).await;
    told(&mut bob, "skin", "Changed.").await;
    sees(&mut ann, "Bob", UNIFORM).await;

    // Without its package, the next reload removes the plugin and its skins.
    std::fs::remove_file(dir.path.join("orewyn_test_nick.wasm")).unwrap();
    sees(&mut ann, "Bob", OWN).await;
    instance.shutdown().await;
}
