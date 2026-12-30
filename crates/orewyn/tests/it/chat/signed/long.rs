//! Long conversations, which the signature cache and the window of last seen
//! messages must survive.

use crate::common::clock;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use orewyn::tools::testclient::{ChatKind, Seen, StubSessionService, TestClient};

use super::{ANN, BOB, CAT, online, signer};
use crate::common;
use crate::common::lists::Lists;
use crate::common::movement::PATIENCE;

/// An online instance where all three are operators, whom no throttle stops:
/// each says more lines in a row than the spam throttle allows others.
async fn start(stub: &StubSessionService, lists: &Lists) -> orewyn::instance::Instance {
    let op = |id, name| format!(r#"{{"uuid":"{id}","name":"{name}","level":4}}"#);
    let all = [op(ANN, "Ann"), op(BOB, "Bob"), op(CAT, "Cat")];
    let ops = format!("[{}]", all.join(","));
    lists.write("ops.json", &ops);
    let extra = "max-packets-per-second = 100000\n";
    let toml = format!("{}{}{extra}", online(stub), lists.toml());
    common::start(&toml).await
}

/// Reads every client in turns until each has `count` signed lines, each
/// verified on the way. A client that waits its turn still answers the
/// keep-alives, so none of them is lost to the wait for another.
async fn hear(clients: &mut [&mut TestClient], count: usize) -> Result<(), String> {
    let deadline = clock::now() + PATIENCE;
    let mut heard = vec![0; clients.len()];
    let mut other = vec![Vec::new(); clients.len()];
    while heard.iter().any(|h| *h < count) {
        let each = clients.iter_mut().zip(&mut heard).zip(&mut other);
        for (i, ((client, heard), other)) in each.enumerate() {
            let next = client.next_seen(Duration::from_millis(10)).await;
            let next = next.map_err(|e| format!("client {i}: {e}"))?;
            if let Some(Seen::Disconnected(why)) = next {
                return Err(format!("client {i}: {why}"));
            }
            let chat = client.take_chat();
            *heard += chat.iter().filter(|c| c.kind == ChatKind::Signed).count();
            other.extend(chat.into_iter().filter(|c| c.kind != ChatKind::Signed));
        }
        if clock::now() > deadline {
            let got = format!("of {count} lines: {heard:?}, others {other:?}");
            return Err(format!("a line does not arrive; {got}"));
        }
    }
    Ok(())
}

/// What every client got and has not read yet.
async fn unread(clients: &mut [&mut TestClient]) -> String {
    let mut report = String::new();
    for (i, client) in clients.iter_mut().enumerate() {
        let seen = client.seen_for(Duration::from_secs(2)).await;
        let _ = write!(report, "\n  client {i} got {seen:?}");
    }
    report
}

/// What is left to read, then who still gets a line of whom: that tells a
/// line that was refused from a player who was lost (orewyn/orewyn#2922).
async fn probe(clients: &mut [&mut TestClient]) -> String {
    let mut report = unread(clients).await;
    for speaker in 0..clients.len() {
        if let Some(client) = clients.get_mut(speaker) {
            let said = client.say(&format!("probe {speaker}")).await;
            let _ = write!(report, "\nclient {speaker} probes: {said:?}");
        }
        report += &unread(clients).await;
    }
    report
}

/// The client `speaker` says `text`, and every client reads it.
async fn round(clients: &mut [&mut TestClient], speaker: usize, text: &str, since: Instant) {
    clients[speaker].say(text).await.unwrap();
    if let Err(why) = hear(clients, 1).await {
        let at = clock::since(since);
        let after = probe(clients).await;
        panic!("{why}\n{text:?} of client {speaker}, {at:?} in{after}");
    }
}

#[tokio::test]
async fn long_chat_verifies_for_late_joiners_and_after_a_reconnect() {
    let since = clock::now();
    let stub = StubSessionService::start().await.unwrap();
    let lists = Lists::new("chat-signed-long");
    let instance = start(&stub, &lists).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    eprintln!("Ann and Bob are in after {:?}", clock::since(since));
    for n in 0..150 {
        let speaker = usize::from(n % 3 == 0);
        let text = format!("{n}");
        round(&mut [&mut ann, &mut bob], speaker, &text, since).await;
    }
    eprintln!("150 lines after {:?}", clock::since(since));
    let mut cat = signer(&instance, &stub, ("Cat", CAT)).await;
    eprintln!("Cat is in after {:?}", clock::since(since));
    for n in 0..30 {
        let speaker = usize::from(n % 2 == 0);
        let text = format!("late {n}");
        round(&mut [&mut ann, &mut bob, &mut cat], speaker, &text, since).await;
    }
    drop(bob);
    clock::sleep(Duration::from_millis(500)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    eprintln!("Bob is back after {:?}", clock::since(since));
    for n in 0..30 {
        let text = format!("back {n}");
        round(&mut [&mut ann, &mut bob, &mut cat], n % 3, &text, since).await;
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
        hear(&mut [&mut ann], batch).await.unwrap();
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
