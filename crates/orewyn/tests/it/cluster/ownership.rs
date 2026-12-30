//! Claims of keys: one game instance holds a key at a time, and what an earlier
//! holder writes late changes nothing.

use crate::common::clock;
use orewyn::clock::SystemClock;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Claim, Instance, Outbox, Service};
use orewyn::net::link::{Role, certs};

use super::service::{cluster, service_at, start_named};

const WAIT: Duration = Duration::from_secs(60);

pub(super) async fn linked(game: &Instance) -> Outbox {
    let mut up = game.service_linked();
    let up = tokio::time::timeout(WAIT, up.wait_for(|up| *up)).await;
    up.unwrap().unwrap();
    game.outbox().unwrap()
}

async fn started(dir: &Path) -> (Service, Instance, Instance) {
    cluster(dir);
    certs::issue(dir, &"game-2".parse().unwrap(), Role::Game, 1, &SystemClock).unwrap();
    let service = service_at(dir, "127.0.0.1:0").await;
    let address = service.local_addr().to_string();
    let first = start_named(dir, "game-1", &address).await;
    let second = start_named(dir, "game-2", &address).await;
    (service, first, second)
}

async fn taken(outbox: &Outbox, key: &str) -> (u64, Option<Vec<u8>>) {
    match outbox.claim(key).await.unwrap() {
        Claim::Taken { epoch, value } => (epoch, value),
        Claim::Held { by } => panic!("{key} is held by {by}"),
    }
}

pub(super) async fn written(delivery: orewyn::instance::Delivery) -> bool {
    let answer = tokio::time::timeout(WAIT, delivery.written()).await;
    answer.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_passes_to_the_next_instance_after_its_release() {
    let dir = tempfile::tempdir().unwrap();
    let (service, first, second) = started(dir.path()).await;
    let (one, two) = (linked(&first).await, linked(&second).await);

    let (epoch, value) = taken(&one, "player").await;
    assert_eq!(value, None);
    let held = two.claim("player").await.unwrap();
    assert_eq!(
        held,
        Claim::Held {
            by: "game-1".to_owned()
        }
    );
    // The holder's own claim sees what it wrote just before, without a wait.
    drop(one.put("player", epoch, b"apple").await.unwrap());
    let (epoch, value) = taken(&one, "player").await;
    assert_eq!(value.as_deref(), Some(&b"apple"[..]));

    let save = one.put("player", epoch, b"two apples").await.unwrap();
    let release = one.release("player", epoch).await.unwrap();
    assert!(written(save).await);
    assert!(written(release).await);
    let (next, value) = taken(&two, "player").await;
    assert!(next > epoch);
    assert_eq!(value.as_deref(), Some(&b"two apples"[..]));

    // What the earlier holder still sends is refused, and ends no hold.
    let late = one.put("player", epoch, b"old").await.unwrap();
    assert!(!written(late).await);
    let late = one.release("player", epoch).await.unwrap();
    assert!(!written(late).await);
    let held = one.claim("player").await.unwrap();
    assert_eq!(
        held,
        Claim::Held {
            by: "game-2".to_owned()
        }
    );
    first.shutdown().await;
    second.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_key_of_a_lost_instance_is_taken_over() {
    let dir = tempfile::tempdir().unwrap();
    let (service, first, second) = started(dir.path()).await;
    let (one, two) = (linked(&first).await, linked(&second).await);
    let (epoch, _) = taken(&one, "player").await;
    let save = one.put("player", epoch, b"apple").await.unwrap();
    assert!(written(save).await);
    first.shutdown().await;

    // Not at once: the holder may still be dialling, with writes to send.
    let held = two.claim("player").await.unwrap();
    assert!(matches!(held, Claim::Held { .. }), "{held:?}");
    let claim = async {
        loop {
            match two.claim("player").await.unwrap() {
                Claim::Taken { epoch, value } => break (epoch, value),
                Claim::Held { .. } => clock::sleep(Duration::from_millis(200)).await,
            }
        }
    };
    let (next, value) = tokio::time::timeout(WAIT, claim).await.unwrap();
    assert!(next > epoch);
    assert_eq!(value.as_deref(), Some(&b"apple"[..]));
    second.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claim_without_the_service_fails_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (service, first, second) = started(dir.path()).await;
    let one = linked(&first).await;
    let mut up = first.service_linked();
    service.shutdown().await;
    let down = tokio::time::timeout(WAIT, up.wait_for(|up| !*up)).await;
    down.unwrap().unwrap();
    let error = one.claim("player").await.unwrap_err();
    assert!(format!("{error:#}").contains("away"), "{error:#}");
    first.shutdown().await;
    second.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claim_that_the_caller_gave_up_leaves_the_key_free() {
    let dir = tempfile::tempdir().unwrap();
    let (service, first, second) = started(dir.path()).await;
    let (one, two) = (linked(&first).await, linked(&second).await);
    // Given up at different points: before the claim is sent, and after.
    for micros in [0, 50, 200, 500, 1_000, 5_000] {
        let key = format!("player-{micros}");
        let claim = tokio::time::timeout(Duration::from_micros(micros), one.claim(&key)).await;
        if let Ok(claim) = claim {
            let Claim::Taken { epoch, .. } = claim.unwrap() else {
                panic!("{key} is held");
            };
            assert!(written(one.release(&key, epoch).await.unwrap()).await);
        }
        let free = async {
            while matches!(two.claim(&key).await.unwrap(), Claim::Held { .. }) {
                clock::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(WAIT, free).await.unwrap();
    }
    first.shutdown().await;
    second.shutdown().await;
    service.shutdown().await;
}
