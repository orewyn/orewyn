//! Long conversations, which the signature cache and the window of last seen
//! messages must survive.

use std::time::Duration;

use orewyn::tools::testclient::{ChatKind, Seen, StubSessionService, TestClient};

use super::{ANN, BOB, CAT, online, signer};
use crate::common;
use crate::common::lists::Lists;
use crate::common::movement::PATIENCE;

/// An online instance where Ann and Bob are operators, whom no throttle stops.
async fn start(stub: &StubSessionService, lists: &Lists) -> orewyn::instance::Instance {
    let op = |id, name| format!(r#"{{"uuid":"{id}","name":"{name}","level":4}}"#);
    let ops = format!("[{},{}]", op(ANN, "Ann"), op(BOB, "Bob"));
    lists.write("ops.json", &ops);
    let extra = "max-packets-per-second = 100000\n";
    let toml = format!("{}{}{extra}", online(stub), lists.toml());
    common::start(&toml).await
}

/// Reads until `count` signed lines arrived, each verified on the way.
async fn hears(client: &mut TestClient, count: usize) {
    let mut heard = 0;
    let mut other = Vec::new();
    while heard < count {
        let next = client.next_seen(PATIENCE).await.unwrap();
        let next = next
            .unwrap_or_else(|| panic!("the line arrives: {heard} of {count}; others {other:?}"));
        assert!(!matches!(next, Seen::Disconnected(_)), "{next:?}");
        let chat = client.take_chat();
        heard += chat.iter().filter(|c| c.kind == ChatKind::Signed).count();
        other.extend(chat.into_iter().filter(|c| c.kind != ChatKind::Signed));
    }
}

#[tokio::test]
async fn long_chat_verifies_for_late_joiners_and_after_a_reconnect() {
    let stub = StubSessionService::start().await.unwrap();
    let lists = Lists::new("chat-signed-long");
    let instance = start(&stub, &lists).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    for n in 0..150 {
        let speaker = if n % 3 == 0 { &mut bob } else { &mut ann };
        speaker.say(&format!("{n}")).await.unwrap();
        hears(&mut ann, 1).await;
        hears(&mut bob, 1).await;
    }
    let mut cat = signer(&instance, &stub, ("Cat", CAT)).await;
    for n in 0..30 {
        let speaker = if n % 2 == 0 { &mut bob } else { &mut ann };
        speaker.say(&format!("late {n}")).await.unwrap();
        for client in [&mut ann, &mut bob, &mut cat] {
            hears(client, 1).await;
        }
    }
    drop(bob);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    for n in 0..30 {
        let speaker = [&mut ann, &mut bob, &mut cat];
        let speaker = speaker.into_iter().nth(n % 3).unwrap();
        speaker.say(&format!("back {n}")).await.unwrap();
        for client in [&mut ann, &mut bob, &mut cat] {
            hears(client, 1).await;
        }
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_that_never_acknowledges_is_disconnected_past_4096_messages() {
    let stub = StubSessionService::start().await.unwrap();
    let lists = Lists::new("chat-signed-pending");
    let instance = start(&stub, &lists).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    bob.never_acknowledge();
    // 20 places are tracked from the start, so the 4077th message is one too many.
    let (batch, batches) = (100, 41);
    let mut got = 0;
    let mut kicked = None;
    for n in 0..batches {
        for i in 0..batch {
            ann.say(&format!("{n} {i}")).await.unwrap();
        }
        hears(&mut ann, batch).await;
        while kicked.is_none() && got < (n + 1) * batch {
            match bob.next_seen(PATIENCE).await.unwrap().expect("more") {
                Seen::Disconnected(why) => kicked = Some(why),
                _ => got += bob.take_chat().len(),
            }
        }
    }
    let why = kicked.expect("disconnected");
    assert_eq!(why, "multiplayer.disconnect.too_many_pending_chats");
    assert!((4000..=4077).contains(&got), "{got}");
    instance.shutdown().await;
}
