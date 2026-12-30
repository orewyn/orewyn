//! Signed chat between clients (orewyn/orewyn#2622). The test client verifies
//! every signature that it is sent, and fails on one that does not fit.

mod commands;
mod late;
mod long;
mod refused;
mod removal;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{
    ChatKind, ChatReceived, Joined, LoginOutcome, StubSessionService, TestClient,
};

use crate::common;
use common::clients::only;
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, hears_only, join, message, nothing_for, seen};

pub(crate) const ANN: Uuid = Uuid::from_u128(0xa11);
pub(crate) const BOB: Uuid = Uuid::from_u128(0xb0b);
pub(crate) const CAT: Uuid = Uuid::from_u128(0xca7);

/// A time `seconds` from now, in milliseconds since 1970.
pub(crate) fn from_now(seconds: i64) -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_millis()).unwrap() + seconds * 1000
}

pub(crate) fn online(stub: &StubSessionService) -> String {
    format!("services-discovery-url = {:?}\n", stub.discovery_url())
}

async fn enforces(instance: &Instance) -> bool {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    status["enforcesSecureChat"].as_bool().unwrap()
}

/// Waits until `instance`, with `chat-signing` at its default, has read the
/// keys of the services: its status says so.
async fn keys_read(instance: &Instance) {
    let started = tokio::time::Instant::now();
    while !enforces(instance).await {
        assert!(started.elapsed() < PATIENCE, "the keys are not read");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// An online instance with the config `extra`, once it has read the keys of
/// the services.
async fn start(stub: &StubSessionService, extra: &str) -> Instance {
    let instance = common::start(&format!("{}{extra}", online(stub))).await;
    if !extra.contains("chat-signing") {
        keys_read(&instance).await;
    }
    instance
}

/// Logs in as `name` with the ID `id`, and joins, without a chat session.
pub(crate) async fn enter(
    address: std::net::SocketAddr,
    stub: &StubSessionService,
    (name, id): (&str, Uuid),
) -> (TestClient, Joined) {
    // A game instance behind a proxy that just started takes no identity for
    // a few seconds.
    let started = tokio::time::Instant::now();
    let mut client = loop {
        let mut client = TestClient::connect(address).await.unwrap();
        let outcome = client
            .login(name, |name, server_id| stub.join(name, server_id, id))
            .await
            .unwrap();
        if matches!(outcome, LoginOutcome::Finished(_)) {
            break client;
        }
        assert!(started.elapsed() < PATIENCE, "{outcome:?}");
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    client.recipe_book = false;
    client.configure(None).await.unwrap();
    let joined = client.join().await.unwrap();
    (client, joined)
}

/// [`enter`] with a chat session that the instance has taken.
pub(crate) async fn signer(
    instance: &Instance,
    stub: &StubSessionService,
    who: (&str, Uuid),
) -> TestClient {
    let (mut client, _) = enter(instance.local_addr(), stub, who).await;
    start_session(&mut client, stub, who.1).await;
    client.take_chat();
    client
}

/// Announces a chat session for `client`, the player `id`, until it is taken:
/// an instance that has not read the services' keys yet ignores one.
pub(crate) async fn start_session(client: &mut TestClient, stub: &StubSessionService, id: Uuid) {
    let started = tokio::time::Instant::now();
    while !client.chat_session_taken() {
        assert!(started.elapsed() < PATIENCE, "the session is not taken");
        let key = stub.player_key(id, from_now(3600)).unwrap();
        client.chat_session(key).await.unwrap();
        seen(client, 300).await;
    }
}

/// The lines of chat that reach a client: `count` or more, and those that follow soon.
pub(crate) async fn lines(client: &mut TestClient, count: usize) -> Vec<ChatReceived> {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut got = client.take_chat();
    while got.len() < count && tokio::time::Instant::now() < deadline {
        seen(client, 100).await;
        got.extend(client.take_chat());
    }
    nothing_for(client, 800, |_| false).await;
    got.extend(client.take_chat());
    got
}

pub(crate) fn line(kind: ChatKind, text: &str, sender: Option<Uuid>) -> ChatReceived {
    ChatReceived {
        kind,
        line: text.to_owned(),
        sender,
    }
}

#[tokio::test]
async fn a_signed_message_reaches_every_player_signed() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let (_, joined) = enter(instance.local_addr(), &stub, ("Cat", CAT)).await;
    assert!(joined.enforces_secure_chat);
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    for (text, from) in [("hello", ANN), ("hi", BOB), ("bye", ANN), ("bye", ANN)] {
        let (speaker, name) = match from {
            ANN => (&mut ann, "Ann"),
            _ => (&mut bob, "Bob"),
        };
        speaker.say(text).await.unwrap();
        let shown = format!("<{name}> {text}");
        let expected = [line(ChatKind::Signed, &shown, Some(from))];
        assert_eq!(lines(&mut ann, 1).await, expected);
        assert_eq!(lines(&mut bob, 1).await, expected);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_format_stays_signed_and_a_replaced_text_is_disguised() {
    let stub = StubSessionService::start().await.unwrap();
    let cache = common::user_cache();
    let extra = format!("user-cache-file = {cache:?}\n{}{TWO_WORLDS}", online(&stub));
    let instance = plugins::start(&only("test:chat"), &extra).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    lines(&mut ann, 0).await;
    for (typed, expected) in [
        ("hi", line(ChatKind::Signed, "[gold][Ann] hi", Some(ANN))),
        (
            "shout hi",
            line(ChatKind::Disguised, "[gold][Ann] HI", None),
        ),
        ("only psst", line(ChatKind::Disguised, "<Ann> psst", None)),
        (
            "again",
            line(ChatKind::Signed, "[gold][Ann] again", Some(ANN)),
        ),
    ] {
        ann.say(typed).await.unwrap();
        for client in [&mut ann, &mut bob] {
            assert_eq!(lines(client, 1).await, std::slice::from_ref(&expected));
        }
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn without_a_session_a_message_is_unsigned_and_off_sends_system_messages() {
    for (toml, kind, sender) in [
        ("online-mode = false\n", ChatKind::Unsigned, true),
        (
            "online-mode = false\nchat-signing = \"off\"\n",
            ChatKind::System,
            false,
        ),
    ] {
        let instance = common::start(toml).await;
        let (mut ann, joined) = join(&instance, "Ann").await;
        assert!(!joined.enforces_secure_chat && !enforces(&instance).await);
        seen(&mut ann, 300).await;
        ann.take_chat();
        ann.say("hi").await.unwrap();
        let ann_id = orewyn::tools::testclient::auth::offline_uuid("Ann");
        let expected = line(kind, "<Ann> hi", sender.then_some(ann_id));
        assert_eq!(lines(&mut ann, 1).await, [expected]);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn require_refuses_a_player_without_a_session_and_relay_lets_them_chat() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let (mut ann, _) = enter(instance.local_addr(), &stub, ("Ann", ANN)).await;
    let (mut bob, _) = enter(instance.local_addr(), &stub, ("Bob", BOB)).await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 300).await;
    ann.say("hi").await.unwrap();
    // A red line, and no disconnect.
    let red = message("[red]chat.disabled.missingProfileKey");
    hears_only(&mut ann, &red).await;
    nothing_for(&mut bob, 300, |_| true).await;
    instance.shutdown().await;

    let instance = start(&stub, "chat-signing = \"relay\"\n").await;
    let (mut ann, joined) = enter(instance.local_addr(), &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    assert!(!joined.enforces_secure_chat);
    seen(&mut ann, 300).await;
    ann.take_chat();
    ann.say("hi").await.unwrap();
    let expected = [line(ChatKind::Unsigned, "<Ann> hi", Some(ANN))];
    assert_eq!(lines(&mut bob, 1).await, expected);
    bob.say("signed").await.unwrap();
    let expected = line(ChatKind::Signed, "<Bob> signed", Some(BOB));
    // Ann's own line comes first.
    assert_eq!(lines(&mut ann, 2).await.last(), Some(&expected));
    instance.shutdown().await;
}
