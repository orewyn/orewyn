//! What the service storage refuses, so that one game instance cannot damage a
//! key for those that come after it.

use std::time::Duration;

use orewyn::instance::{Claim, Delivery, Outbox, Service};

use super::service::{cluster, service_config, start_game};

const WAIT: Duration = Duration::from_secs(60);

async fn linked(game: &orewyn::instance::Instance) -> Outbox {
    let mut up = game.service_linked();
    let up = tokio::time::timeout(WAIT, up.wait_for(|up| *up)).await;
    up.unwrap().unwrap();
    game.outbox().unwrap()
}

async fn written(delivery: Delivery) -> bool {
    let answer = tokio::time::timeout(WAIT, delivery.written()).await;
    answer.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_link_cannot_raise_an_epoch_or_claim_an_access_entry() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let game = start_game(dir.path(), &service.local_addr().to_string()).await;
    let outbox = linked(&game).await;

    let claim = outbox.claim("player").await.unwrap();
    let Claim::Taken { epoch, .. } = claim else {
        panic!("{claim:?}");
    };
    // An epoch that no claim gave: on a claimed key, and on one never claimed.
    let ahead = outbox.put("player", epoch + 1_000, b"bad").await.unwrap();
    assert!(!written(ahead).await);
    let ahead = outbox.release("player", epoch + 1_000).await.unwrap();
    assert!(!written(ahead).await);
    let ahead = outbox.put("other", 1_000, b"bad").await.unwrap();
    assert!(!written(ahead).await);
    let honest = outbox.put("player", epoch, b"apple").await.unwrap();
    assert!(written(honest).await);
    assert!(written(outbox.release("player", epoch).await.unwrap()).await);

    // An entry of an access list has no holder, so a claim of it ends the link.
    assert!(outbox.claim("access/ban/someone").await.is_err());
    let outbox = linked(&game).await;
    let ban = outbox.put("access/ban/someone", 0, b"banned").await;
    assert!(written(ban.unwrap()).await);
    let claim = outbox.claim("player").await.unwrap();
    assert!(matches!(claim, Claim::Taken { .. }), "{claim:?}");

    game.shutdown().await;
    service.shutdown().await;
}
