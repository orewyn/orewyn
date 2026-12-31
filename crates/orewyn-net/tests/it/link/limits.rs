//! Limits, backpressure and timeouts of an open link.

use crate::link::common;
use orewyn_model::clock::sleep;

use std::time::Duration;

use common::{Cluster, listener, open, speaking};
use orewyn_net::link::{Identity, Limits, Link, LinkError, Listener, Role, TrySendError};

struct Pair {
    listener: Listener,
    proxy: Identity,
    game: Identity,
}

async fn pair(limits: Limits) -> Pair {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    Pair {
        listener: listener(&game, speaking(1), limits).await,
        proxy,
        game,
    }
}

impl Pair {
    async fn open(&self, limits: Limits) -> (Link, Link) {
        let (a, b) = open(&self.listener, &self.proxy, &self.game, speaking(1), limits).await;
        (a.unwrap(), b.unwrap())
    }
}

#[tokio::test]
async fn a_full_queue_pushes_back_and_nothing_is_lost() {
    let limits = Limits {
        max_frame: 256 * 1024,
        queue_len: 4,
        queue_bytes: 256 * 1024,
        ..Limits::default()
    };
    let pair = pair(limits).await;
    let (a, b) = pair.open(limits).await;
    let ((tx, _rx_a), (_tx_b, mut rx)) = (a.split(), b.split());
    let message = |i: u32| {
        let mut m = vec![0; 200 * 1024];
        m[..4].copy_from_slice(&i.to_be_bytes());
        m
    };
    // Nobody takes: the queues and the sockets fill, then sends stop.
    let mut sent = 0;
    loop {
        let next = tx.send(message(sent));
        if tokio::time::timeout(Duration::from_millis(500), next)
            .await
            .is_err()
        {
            break;
        }
        sent += 1;
        assert!(sent < 1000, "the send queue has no bound");
    }
    assert!(matches!(
        tx.try_send(message(sent)),
        Err(TrySendError::Full)
    ));
    for i in 0..sent {
        assert_eq!(rx.recv().await.unwrap().unwrap(), message(i));
    }
    drop(tx);
    assert!(rx.recv().await.unwrap().is_none());
}

#[tokio::test]
async fn messages_over_the_limit_are_refused_on_both_sides() {
    let small = Limits {
        max_frame: 100,
        ..Limits::default()
    };
    let pair = pair(small).await;
    let (a, b) = pair.open(Limits::default()).await;
    let ((tx, _rx_a), (tx_b, mut rx)) = (a.split(), b.split());
    for bad in [Vec::new(), vec![0; 101]] {
        let refused = tx_b.send(bad).await;
        assert!(matches!(refused, Err(LinkError::BadMessageLength { .. })));
    }
    // The sender's limit is higher, so the receiver is the one that refuses.
    tx.send(vec![0; 101]).await.unwrap();
    let failure = rx.recv().await;
    assert!(matches!(
        failure,
        Err(LinkError::FrameTooLong { len: 101, max: 100 })
    ));
    assert!(rx.recv().await.unwrap().is_none());
}

#[tokio::test]
async fn keep_alives_hold_an_idle_link_and_silence_ends_it() {
    let quick = Limits {
        idle_timeout: Duration::from_secs(2),
        ..Limits::default()
    };
    let pair = pair(quick).await;
    let (a, b) = pair.open(quick).await;
    let ((tx, _rx_a), (_tx_b, mut rx)) = (a.split(), b.split());
    // Paused, tokio's time jumps to the next timer whenever both ends wait.
    tokio::time::pause();
    sleep(Duration::from_secs(3)).await;
    tx.send(b"still here".to_vec()).await.unwrap();
    assert_eq!(rx.recv().await.unwrap().unwrap(), &b"still here"[..]);

    tokio::time::resume();
    // A dialer that keeps silent: its keep-alives come too seldom.
    let (a, b) = pair.open(Limits::default()).await;
    let ((_tx, _rx_a), (_tx_b, mut rx)) = (a.split(), b.split());
    tokio::time::pause();
    assert!(matches!(rx.recv().await, Err(LinkError::Timeout(_))));
}

#[tokio::test]
async fn a_listener_over_its_links_says_full() {
    let one = Limits {
        max_links: 1,
        ..Limits::default()
    };
    let pair = pair(one).await;
    let first = pair.open(Limits::default()).await;
    let (dialed, _) = open(&pair.listener, &pair.proxy, &pair.game, speaking(1), one).await;
    assert!(matches!(dialed, Err(LinkError::Full)));
    drop(first);
    // The tasks of the first link end on their own time, so try until then.
    let retry = async {
        loop {
            let limits = Limits::default();
            let (dialed, _) =
                open(&pair.listener, &pair.proxy, &pair.game, speaking(1), limits).await;
            match dialed {
                Ok(_) => break,
                Err(e) => assert!(matches!(e, LinkError::Full), "{e}"),
            }
            sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), retry)
        .await
        .unwrap();
}

/// Queued messages are joined into writes of one TLS record. Lengths around
/// that boundary and of several records arrive whole and in order.
#[tokio::test]
async fn queued_messages_of_every_length_arrive_whole_and_in_order() {
    let pair = pair(Limits::default()).await;
    let (a, b) = pair.open(Limits::default()).await;
    let ((tx, _rx_a), (_tx_b, mut rx)) = (a.split(), b.split());
    let lengths = [1, 100, 16_375, 16_380, 3, 16_384, 40_000, 5, 100_000, 64];
    let messages: Vec<Vec<u8>> = lengths
        .iter()
        .zip(0_u8..)
        .map(|(&len, at)| vec![at; len])
        .collect();
    for message in &messages {
        tx.send(message.clone()).await.unwrap();
    }
    for message in messages {
        assert_eq!(rx.recv().await.unwrap().unwrap(), message);
    }
}
