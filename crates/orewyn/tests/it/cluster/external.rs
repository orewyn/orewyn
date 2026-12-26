//! A proxy sends players to external instances, which speak the Java protocol
//! ([ADR-0296](../../../../docs/adr/ADR-0296-external-instances.md)). A
//! standalone orewyn instance stands in for a Paper or vanilla server here.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::edge::forwarding::{self, Forwarded, ForwardingSecret, Profile, ProfileProperty};
use orewyn::instance::{Instance, Proxy, WorldProviders};
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, Pumped, TestClient};

use super::messages::{WAIT, games_of, start_proxy};
use super::play::join;
use crate::common;
use common::lists::{Lists, offline, run};
use common::packages::package_of;
use common::plugins::Dir;
use common::worlds::seen;

pub(super) async fn external(extra: &str) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let config = Config::from_toml(&format!(
        "data-dir = {data:?}\nbind = \"127.0.0.1\"\nport = 0\n{extra}\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n"
    ))
    .unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap()
}

/// A game instance behind a proxy that also knows `externals`, as name and
/// the lines of its table. `test:route` sends players to them by their name.
/// `extra` goes into the top level of the proxy's config.
pub(super) async fn proxy(
    dir: &std::path::Path,
    ops: &Lists,
    externals: &[(&str, String)],
    extra: &str,
) -> (Dir, Vec<Instance>, Proxy) {
    // The proxy unloads a plugin whose file is gone, so the folder stays.
    let package = package_of("orewyn_test_route");
    let plugins = format!(
        "{extra}plugins = {{ dir = {:?}, cache-dir = \"\" }}\n",
        package.path.display().to_string()
    );
    let game = offline(ops, "");
    let (games, addresses) = games_of(dir, &[&game]).await;
    // The tables of the external instances come after `[cluster.games]`.
    let mut lines = addresses;
    for (name, table) in externals {
        write!(lines, "[cluster.external.{name}]\n{table}").unwrap();
    }
    // The proxy's own operators may move players off an external instance.
    let extra = format!("{}{plugins}", ops.toml());
    let proxy = start_proxy(dir, "proxy-1", &lines, &extra).await;
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| !linked.is_empty()))
        .await
        .unwrap()
        .unwrap();
    (package, games, proxy)
}

/// The table of an external instance with no forwarding.
pub(super) fn at(address: SocketAddr) -> String {
    format!("address = \"{address}\"\n")
}

/// The reason that a login through the proxy is refused with.
async fn refused(proxy: SocketAddr, name: &str) -> String {
    let mut client = TestClient::connect(proxy).await.unwrap();
    match client.login(name, |_, _| {}).await.unwrap() {
        LoginOutcome::Disconnected(reason) => reason.to_string(),
        LoginOutcome::Finished(_) => panic!("{name} was let in"),
    }
}

async fn closed(client: &mut TestClient) -> Pumped {
    client
        .pump_play(Instant::now() + Duration::from_secs(10))
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_of_a_proxy_plays_on_an_external_instance() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external");
    let lobby = external(&offline(&ops, "max-players = 1\n")).await;
    let online = external(&ops.toml()).await;
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let externals = [
        ("lobby", at(lobby.local_addr())),
        ("online", at(online.local_addr())),
        ("gone", at(closed_port)),
    ];
    let (_package, _games, proxy) = proxy(dir.path(), &ops, &externals, "").await;
    let front = proxy.local_addr();

    let mut ann = join(front, "Ann").await;
    let mut lou = join(front, "Lou").await;
    seen(&mut ann, 400).await;
    seen(&mut lou, 400).await;
    // Each is on their own instance, and packets cross both ways.
    let on_lobby = format!("{:?}", run(&mut lou, "list").await);
    assert!(
        on_lobby.contains("Lou") && !on_lobby.contains("Ann"),
        "{on_lobby}"
    );
    lou.say("hello lobby").await.unwrap();
    let heard = format!("{:?}", seen(&mut lou, 800).await);
    assert!(heard.contains("hello lobby"), "{heard}");
    let elsewhere = format!("{:?}", seen(&mut ann, 400).await);
    assert!(!elsewhere.contains("hello lobby"), "{elsewhere}");

    // What the external instance says to a login reaches the player.
    let full = refused(front, "Lea").await;
    assert!(full.contains("The server is full"), "{full}");
    let got = refused(front, "Locked").await;
    assert!(got.contains("Cannot join the instance online."), "{got}");
    let got = refused(front, "Gone").await;
    assert!(got.contains("Cannot join the instance gone."), "{got}");

    // So does what it says when it ends the connection.
    lobby.shutdown().await;
    let end = closed(&mut lou).await;
    assert!(end.closed && end.reason.is_some(), "{end:?}");
}

/// The secret that the proxy of the forwarding test signs with.
const SHARED: &str = "a shared secret";

/// An external instance that accepts forwarding with `secret`, as Paper does.
async fn accepting(dir: &std::path::Path, secret: &str) -> Instance {
    let file = dir.join(secret);
    std::fs::write(&file, secret).unwrap();
    external(&format!(
        "[forwarding]\nmode = \"velocity\"\nsecret-file = {:?}\n",
        file.display().to_string()
    ))
    .await
}

/// Logs in to a proxy that is itself behind a proxy, so that the player has an
/// ID and a skin that no instance could make up.
async fn forwarded(front: SocketAddr, name: &str) -> (TestClient, LoginOutcome) {
    let player = Forwarded::new(
        "203.0.113.7".parse().unwrap(),
        Profile {
            id: Uuid::from_u128(0x0123_4567_89ab_4def_8123_4567_89ab_cdef),
            name: name.to_owned(),
            properties: vec![ProfileProperty {
                name: "textures".to_owned(),
                value: "skin".to_owned(),
                signature: None,
            }],
        },
    );
    // The proxy closes connections until its game instance has said what it is.
    let started = Instant::now();
    loop {
        let secret = ForwardingSecret::new(SHARED).unwrap();
        let player = player.clone();
        let mut client = TestClient::connect(front).await.unwrap();
        client.query_answer = Some(Box::new(move |_, data| {
            Some(forwarding::write(&secret, &player, data))
        }));
        match client.login(name, |_, _| {}).await {
            Ok(outcome) => return (client, outcome),
            Err(e) => assert!(started.elapsed() < WAIT, "{name}: {e}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_external_instance_gets_who_the_player_is_from_the_proxy() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external-forwarding");
    let paper = accepting(dir.path(), SHARED).await;
    let other = accepting(dir.path(), "another secret").await;
    let vanilla = external(&offline(&ops, "")).await;
    let velocity = |i: &Instance| at(i.local_addr()) + "forwarding = \"velocity\"\n";
    let externals = [
        ("paper", velocity(&paper)),
        ("other", velocity(&other)),
        ("vanilla", velocity(&vanilla)),
        ("plain", at(paper.local_addr())),
    ];
    let extra = format!(
        "forwarding.mode = \"velocity\"\nforwarding.secret-file = {:?}\n",
        dir.path().join(SHARED).display().to_string()
    );
    let (_package, _games, proxy) = proxy(dir.path(), &ops, &externals, &extra).await;
    let front = proxy.local_addr();

    // The ID and skin that the instance ends the login with are those that the
    // proxy signed.
    let (_client, outcome) = forwarded(front, "to_paper").await;
    let LoginOutcome::Finished(profile) = outcome else {
        panic!("refused: {outcome:?}");
    };
    assert_eq!(
        profile.id.as_u128(),
        0x0123_4567_89ab_4def_8123_4567_89ab_cdef
    );
    assert_eq!(profile.properties[0].value.as_str(), "skin");

    for (name, why) in [
        // Another secret, and no answer at all.
        ("to_other", "only through its proxy"),
        ("to_plain", "only through its proxy"),
        // An instance that does not ask would give the player another identity.
        ("to_vanilla", "Cannot join the instance vanilla."),
    ] {
        let (_client, outcome) = forwarded(front, name).await;
        let LoginOutcome::Disconnected(reason) = outcome else {
            panic!("{name} was let in");
        };
        assert!(reason.to_string().contains(why), "{name}: {reason}");
    }
}
