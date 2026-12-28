//! Velocity forwarding: a proxy made of the edge's writer side logs players
//! in, and everything else is refused.

use crate::common;
use crate::common::clock::count_ticks;

use std::net::IpAddr;

use orewyn::config::Config;
use orewyn::edge::forwarding::{self, Forwarded, ForwardingSecret};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::json;

const SECRET: &str = "a shared secret";

/// How a test answers the login request.
type Answer = Box<dyn Fn(&[u8]) -> Option<Vec<u8>> + Send>;

/// An instance that accepts forwarding, with its secret in a file.
async fn start(name: &str) -> Instance {
    let file = std::env::temp_dir().join(format!("orewyn-{name}-{}.secret", std::process::id()));
    std::fs::write(&file, format!("{SECRET}\n")).unwrap();
    let path = file.to_str().unwrap();
    // Online mode stays on: forwarding replaces the session check.
    let instance = common::start(&format!(
        "max-connections-per-address = 1\n[forwarding]\nmode = \"velocity\"\nsecret-file = {path:?}\n"
    ))
    .await;
    std::fs::remove_file(file).unwrap();
    instance
}

fn player(name: &str) -> Forwarded {
    Forwarded {
        address: "203.0.113.7".parse::<IpAddr>().unwrap(),
        profile: forwarding::Profile {
            id: Uuid::from_u128(0x0123_4567_89ab_4def_8123_4567_89ab_cdef),
            name: name.to_owned(),
            properties: vec![forwarding::ProfileProperty {
                name: "textures".to_owned(),
                value: "skin".to_owned(),
                signature: Some("signed".to_owned()),
            }],
        },
    }
}

/// A client whose login request is answered by `answer`.
async fn proxy(
    instance: &Instance,
    answer: impl Fn(&[u8]) -> Option<Vec<u8>> + Send + 'static,
) -> (TestClient, LoginOutcome) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.query_answer = Some(Box::new(move |channel, data| {
        assert_eq!(channel, forwarding::CHANNEL);
        answer(data)
    }));
    let outcome = client.login("Steve", |_, _| {}).await.unwrap();
    (client, outcome)
}

fn secret(text: &str) -> ForwardingSecret {
    ForwardingSecret::new(text).unwrap()
}

#[tokio::test]
async fn the_forwarded_player_joins_with_the_real_id_name_and_skin() {
    let instance = start("accept").await;
    let sent = player("Alex");
    let answer = sent.clone();
    let (first, outcome) = proxy(&instance, move |data| {
        Some(forwarding::write(&secret(SECRET), &answer, data))
    })
    .await;
    let LoginOutcome::Finished(profile) = outcome else {
        panic!("refused: {outcome:?}");
    };
    assert_eq!(profile.id, sent.profile.id);
    assert_ne!(profile.id, offline_uuid("Steve"));
    assert_eq!(profile.name.as_str(), "Alex");
    let skin = &profile.properties[0];
    assert_eq!(
        (skin.name.as_str(), skin.value.as_str()),
        ("textures", "skin")
    );
    assert_eq!(skin.signature.as_ref().unwrap().as_str(), "signed");

    // A second player from the proxy's address: the limit per address is off.
    let mut other = player("Sam");
    other.profile.id = Uuid::from_u128(7);
    let (_second, outcome) = proxy(&instance, move |data| {
        Some(forwarding::write(&secret(SECRET), &other, data))
    })
    .await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    drop(first);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_login_without_a_valid_answer_is_refused() {
    let instance = start("refuse").await;
    let wrong_secret: Answer = Box::new(|data| {
        Some(forwarding::write(
            &secret("another secret"),
            &player("Alex"),
            data,
        ))
    });
    let changed: Answer = Box::new(|data| {
        let mut answer = forwarding::write(&secret(SECRET), &player("Alex"), data);
        *answer.last_mut().unwrap() ^= 1;
        Some(answer)
    });
    let bad_name: Answer =
        Box::new(|data| Some(forwarding::write(&secret(SECRET), &player("a b"), data)));
    // No answer is what a client says that connects without a proxy.
    let missing: Answer = Box::new(|_| None);
    for (what, answer) in [
        ("wrong secret", wrong_secret),
        ("changed payload", changed),
        ("bad name", bad_name),
        ("no answer", missing),
    ] {
        let (mut client, outcome) = proxy(&instance, answer).await;
        assert_eq!(
            outcome,
            LoginOutcome::Disconnected(
                json!({ "text": "This server accepts players only through its proxy" })
            ),
            "{what}"
        );
        assert!(client.is_closed().await, "{what}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_secret_under_twelve_bytes_stops_the_start() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let file = std::env::temp_dir().join(format!("orewyn-short-{}.secret", std::process::id()));
    // Eleven bytes and a line end, which is not part of the secret.
    std::fs::write(&file, "elevenbytes\n").unwrap();
    let config = Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n\
         [forwarding]\nmode = \"velocity\"\nsecret-file = {:?}\n",
        file.display().to_string()
    ))
    .unwrap();
    let error = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .err()
        .expect("short secret");
    std::fs::remove_file(file).unwrap();
    let error = format!("{error:#}");
    assert!(error.contains("at least 12 bytes"), "{error}");
}
