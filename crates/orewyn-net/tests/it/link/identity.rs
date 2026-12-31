//! A replayed, old or changed identity token is refused.

use crate::link::common;
use orewyn_model::clock::{Clock as _, ManualClock};

use std::time::{Duration, SystemTime};

use common::{Cluster, listener, open, speaking};
use orewyn_net::link::token::{ReplayGuard, TokenError, Window};
use orewyn_net::link::{Limits, Link, Role};

const PLAYER: &[u8] = b"Ada 069a79f4-44e9-4726-a5be-fca90e38aaf5";

async fn send(from: Link, to: Link, token: Vec<u8>) -> (orewyn_net::link::Peer, Vec<u8>) {
    let peer = to.peer().clone();
    let ((tx, _), (_, mut rx)) = (from.split(), to.split());
    tx.send(token).await.unwrap();
    (peer, rx.recv().await.unwrap().unwrap().to_vec())
}

#[tokio::test]
async fn a_replayed_identity_is_refused_also_on_a_new_link() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let clock = ManualClock::new(SystemTime::UNIX_EPOCH + Duration::from_hours(500_000));
    let start = clock.wall();
    let before = start - Duration::from_secs(10);
    let mut guard = ReplayGuard::new(game.name().clone(), Window::default(), before).unwrap();
    let token = proxy.signer().sign(game.name(), PLAYER, start).unwrap();

    for attempt in 0..2 {
        let (dialed, accepted) =
            open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
        let (peer, got) = send(dialed.unwrap(), accepted.unwrap(), token.clone()).await;
        let verdict = guard.verify(&peer, &got, clock.wall());
        if attempt == 0 {
            assert_eq!(verdict, Ok(PLAYER));
            let again = guard.verify(&peer, &got, clock.wall());
            assert_eq!(again, Err(TokenError::Replayed));
        } else {
            assert_eq!(verdict, Err(TokenError::Replayed));
        }
    }
}

#[tokio::test]
async fn old_changed_misdirected_and_foreign_tokens_are_refused() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let second = cluster.identity("proxy-2", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let (dialed, accepted) = open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
    let (dialed, accepted) = (dialed.unwrap(), accepted.unwrap());
    let (from_proxy, from_game) = (accepted.peer().clone(), dialed.peer().clone());

    let clock = ManualClock::new(SystemTime::UNIX_EPOCH + Duration::from_hours(500_000));
    let start = clock.wall();
    let at = |s: u64| start + Duration::from_secs(s);
    let window = Window {
        capacity: 2,
        ..Window::default()
    };
    let mut guard = ReplayGuard::new(game.name().clone(), window, start).unwrap();
    let sign = |now| proxy.signer().sign(game.name(), PLAYER, now).unwrap();
    let mut check = |token: &[u8], now| guard.verify(&from_proxy, token, now).map(<[u8]>::to_vec);

    let good = sign(at(10));
    for bit in [0, 1, 9, 30, good.len() - 1] {
        let mut changed = good.clone();
        changed[bit] ^= 1;
        assert!(check(&changed, at(10)).is_err(), "byte {bit}");
    }
    assert_eq!(check(&good[..20], at(10)), Err(TokenError::Malformed));
    assert_eq!(check(&good, at(41)), Err(TokenError::Expired));
    assert_eq!(check(&sign(at(100)), at(45)), Err(TokenError::NotYetValid));
    let before_start = sign(start - Duration::from_secs(1));
    assert_eq!(check(&before_start, at(41)), Err(TokenError::Expired));
    let other = proxy.signer().sign(proxy.name(), PLAYER, at(41)).unwrap();
    assert_eq!(check(&other, at(41)), Err(TokenError::WrongAudience));
    let forged = second.signer().sign(game.name(), PLAYER, at(41)).unwrap();
    assert_eq!(check(&forged, at(41)), Err(TokenError::BadSignature));
    // A full memory refuses, and frees itself as tokens age out.
    assert!(check(&sign(at(41)), at(41)).is_ok());
    assert!(check(&sign(at(42)), at(42)).is_ok());
    assert_eq!(check(&sign(at(43)), at(43)), Err(TokenError::Busy));
    assert!(check(&sign(at(80)), at(80)).is_ok());

    let own = game.signer().sign(game.name(), PLAYER, at(80)).unwrap();
    assert_eq!(
        guard.verify(&from_game, &own, at(80)),
        Err(TokenError::NotAProxy)
    );
}

#[tokio::test]
async fn a_restart_does_not_let_a_token_in_again() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let (_dialed, accepted) = open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
    let from_proxy = accepted.unwrap().peer().clone();

    // The proxy's clock runs ahead by less than the allowed skew.
    let clock = ManualClock::new(SystemTime::UNIX_EPOCH + Duration::from_hours(500_000));
    let start = clock.wall();
    let ahead = start + Duration::from_secs(4);
    let token = proxy.signer().sign(game.name(), PLAYER, ahead).unwrap();
    let restart = start + Duration::from_secs(1);
    let mut guard = ReplayGuard::new(game.name().clone(), Window::default(), restart).unwrap();
    assert_eq!(
        guard.verify(&from_proxy, &token, restart),
        Err(TokenError::Expired)
    );
}
