//! A game instance believes only an identity that a proxy signed for it,
//! lately, and it believes each once. The test speaks as the proxy.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::path::Path;
use std::time::{Duration, SystemTime};

use orewyn::instance::Instance;
use orewyn::instance::protocol::{PlayerIdentity, ToGame, ToProxy, VERSION, decode, encode};
use orewyn::model::{LoginDecision, Text};
use orewyn::net::link::{Identity, InstanceName, Limits, Link, Role, Versions, certs, connect};
use uuid::Uuid;

use super::messages::{WAIT, connection, profile};
use crate::common;

/// A proxy's end of a link, made by hand.
struct Liar {
    identity: Identity,
    link: (
        orewyn::net::link::LinkSender,
        orewyn::net::link::LinkReceiver,
    ),
    next: u64,
}

async fn link(identity: &Identity, game: &Instance) -> Link {
    let name: InstanceName = "game-1".parse().unwrap();
    let limits = Limits::default();
    connect(
        game.local_addr(),
        identity,
        &name,
        Role::Game,
        Versions::only(VERSION),
        limits,
    )
    .await
    .unwrap()
}

impl Liar {
    async fn new(certificates: &Path, game: &Instance) -> Self {
        let name: InstanceName = "proxy-1".parse().unwrap();
        let identity = Identity::load(certificates, &name).unwrap();
        let link = link(&identity, game).await.split();
        Self {
            identity,
            link,
            next: 0,
        }
    }

    fn sign(&self, audience: &str, at: SystemTime) -> Vec<u8> {
        let player = PlayerIdentity {
            profile: profile("someone"),
            remote_ip: connection().remote_ip,
        };
        let audience: InstanceName = audience.parse().unwrap();
        let payload = encode(&player).unwrap();
        self.identity
            .signer()
            .sign(&audience, &payload, at)
            .unwrap()
    }

    async fn send(&self, message: &ToGame) {
        self.link.0.send(encode(message).unwrap()).await.unwrap();
    }

    /// The first answer that is neither the cookie list nor the view.
    async fn answer(&mut self) -> ToProxy {
        loop {
            let bytes = tokio::time::timeout(WAIT, self.link.1.recv())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            match decode(&bytes).unwrap() {
                ToProxy::Cookies(_) | ToProxy::World(_) => {}
                other => return other,
            }
        }
    }

    async fn login(&mut self, token: &[u8]) -> LoginDecision {
        self.next += 1;
        let message = ToGame::Login {
            id: self.next,
            identity: token.to_vec(),
            connection: connection(),
            cookies: Vec::new(),
            trace: None,
        };
        self.send(&message).await;
        match self.answer().await {
            ToProxy::Login { id, decision, .. } if id == self.next => decision,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replayed_expired_or_altered_identity_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    certs::create_ca(dir.path()).unwrap();
    for (instance, role) in [("proxy-1", Role::Proxy), ("game-1", Role::Game)] {
        certs::issue(dir.path(), &instance.parse().unwrap(), role, 1).unwrap();
    }
    let game = common::start(&format!(
        "mode = \"game\"\n[cluster]\nname = \"game-1\"\ncertificates = '{}'\nlisten = \"127.0.0.1:0\"\n",
        dir.path().display()
    ))
    .await;
    let mut proxy = Liar::new(dir.path(), &game).await;

    // A game instance that just started takes no token for a few seconds.
    let good = tokio::time::timeout(WAIT, async {
        loop {
            let token = proxy.sign("game-1", SystemTime::now());
            if proxy.login(&token).await == LoginDecision::Allow {
                return token;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .unwrap();

    // The gate's own reason: no other refusal may stand in for it.
    let reason = Text::plain("Your identity could not be verified. Try again.");
    let refused = |decision| decision == LoginDecision::Refuse(reason.clone());
    assert!(refused(proxy.login(&good).await), "replayed");
    let mut second = Liar::new(dir.path(), &game).await;
    assert!(
        refused(second.login(&good).await),
        "replayed on another link"
    );
    let old = proxy.sign("game-1", SystemTime::now() - Duration::from_secs(60));
    assert!(refused(proxy.login(&old).await), "expired");
    let other = proxy.sign("game-2", SystemTime::now());
    assert!(refused(proxy.login(&other).await), "for another instance");
    let mut altered = proxy.sign("game-1", SystemTime::now());
    let at = altered.len() - 70;
    altered[at] ^= 1;
    assert!(refused(proxy.login(&altered).await), "altered");

    // Only the accepted login's player joins, and only once.
    for (session, uuid) in [(8, Uuid::from_u128(999)), (9, profile("someone").uuid)] {
        let join = |session| ToGame::Joined {
            session,
            uuid,
            connection: connection(),
            properties: Vec::new(),
            trace: None,
        };
        proxy.send(&join(session)).await;
        if session == 9 {
            proxy.send(&join(10)).await;
        }
    }
    let mut closed = Vec::new();
    while closed.len() < 2 {
        if let ToProxy::Closed { session } = proxy.answer().await {
            closed.push(session);
        }
    }
    // Answers are sent by tasks of their own, in no set order.
    closed.sort_unstable();
    assert_eq!(closed, [8, 10]);
    game.shutdown().await;
}
