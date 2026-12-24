//! `op`, `ban` and `whitelist add` with a player who is away, in online mode.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::instance::replay::run as replay;
use orewyn::kernel::replay::{MemorySink, RecordingRequest, read};
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, StubSessionService, TestClient};

use crate::common;
use common::lists::{Lists, run};
use common::rcon::Rcon;
use common::worlds::message;

const ALICE: Uuid = Uuid::from_u128(0x1111_1111_1111_4111_8111_1111_1111_1111);
const BOB: Uuid = Uuid::from_u128(0x2222_2222_2222_4222_8222_2222_2222_2222);
const CARL: Uuid = Uuid::from_u128(0x3333_3333_3333_4333_8333_3333_3333_3333);

async fn start(stub: &StubSessionService, lists: &Lists) -> (Instance, Rcon) {
    let toml = format!(
        "services-discovery-url = {:?}\nuser-cache-file = {:?}\n{}\
         [rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n",
        stub.discovery_url(),
        lists.path("usercache.json"),
        lists.toml(),
    );
    let instance = common::start(&toml).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    (instance, admin)
}

/// Logs in and goes to play; the refusal if there is one.
async fn join(
    instance: &Instance,
    stub: &StubSessionService,
    name: &str,
    id: Uuid,
) -> Result<TestClient, String> {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client
        .login(name, |name, server_id| stub.join(name, server_id, id))
        .await
        .unwrap();
    if let LoginOutcome::Disconnected(reason) = outcome {
        return Err(reason.to_string());
    }
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    Ok(client)
}

#[tokio::test]
async fn a_player_who_is_away_is_listed_with_the_id_of_their_profile() {
    let stub = StubSessionService::start().await.unwrap();
    stub.register("Alice", ALICE);
    stub.register("Bob", BOB);
    let lists = Lists::new("lookup");
    let (instance, mut admin) = start(&stub, &lists).await;

    // The profile's spelling of the name is kept.
    assert_eq!(
        admin.run("whitelist add alice").await,
        "Added Alice to the whitelist"
    );
    assert!(lists.read("whitelist.json").contains(&ALICE.to_string()));
    assert_eq!(admin.run("ban Bob griefing").await, "Banned Bob: griefing");
    let refused = join(&instance, &stub, "Bob", BOB).await.err().unwrap();
    assert!(refused.contains("griefing"), "{refused}");
    assert_eq!(admin.run("op nobody").await, "That player does not exist");
    assert_eq!(
        admin.run("op not-a-name").await,
        "That player does not exist"
    );

    // An operator asks from the game too.
    let mut ann = join(&instance, &stub, "Ann", CARL).await.unwrap();
    admin.run("op Ann").await;
    common::worlds::seen(&mut ann, 500).await;
    stub.register("Dora", Uuid::from_u128(4));
    let said = run(&mut ann, "whitelist add Dora").await;
    assert!(
        said.contains(&message("Added Dora to the whitelist")),
        "{said:?}"
    );

    // Without the service, a player of the cache is still known.
    stub.set_down(true);
    assert_eq!(admin.run("op Alice").await, "Made Alice a server operator");
    assert!(lists.read("ops.json").contains(&ALICE.to_string()));
    assert_eq!(
        admin.run("op Erin").await,
        "Could not look up Erin: the profile service did not answer. Try again later"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_seen_before_needs_no_lookup_after_a_restart() {
    let stub = StubSessionService::start().await.unwrap();
    let lists = Lists::new("lookup-seen");
    let (instance, _) = start(&stub, &lists).await;
    let mut carl = join(&instance, &stub, "Carl", CARL).await.unwrap();
    // The kernel takes the join at its next tick.
    common::worlds::seen(&mut carl, 500).await;
    drop(carl);
    instance.shutdown().await;
    let cache = lists.read("usercache.json");
    assert!(cache.contains("Carl"), "cache: {cache:?}");

    // The stub knows no profile: the cache alone answers.
    let (instance, mut admin) = start(&stub, &lists).await;
    assert_eq!(
        admin.run("ban carl").await,
        "Banned Carl: Banned by an operator."
    );
    assert!(
        lists
            .read("banned-players.json")
            .contains(&CARL.to_string())
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lookup_replays_without_the_service() {
    let stub = StubSessionService::start().await.unwrap();
    stub.register("Alice", ALICE);
    let lists = Lists::new("lookup-replay");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nservices-discovery-url = {:?}\n\
         user-cache-file = {:?}\ndata-dir = {:?}\n{}\
         [rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n\
         [worlds.\"orewyn:world\"]\n",
        stub.discovery_url(),
        lists.path("usercache.json"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"),
        lists.toml(),
    );
    let config = Config::from_toml(&text).unwrap();
    let sink = MemorySink::new();
    let mut header = orewyn::instance::replay::header(&config);
    header.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    };
    let instance = Instance::start_recorded(&config, Vec::new(), Some(recording))
        .await
        .unwrap();
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    assert_eq!(
        admin.run("ban alice").await,
        "Banned Alice: Banned by an operator."
    );
    instance.shutdown().await;
    drop(stub);

    let file = read(&sink.bytes()).unwrap();
    let outcome = tokio::task::spawn_blocking(move || replay(&config, &file, Vec::new(), true))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outcome.divergence, None);
}
