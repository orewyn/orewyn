//! Plugins remove signed messages (orewyn/orewyn#2624).

use crate::common::clock;
use std::time::Duration;

use orewyn::tools::testclient::{ChatKind, StubSessionService};

use super::{ANN, BOB, line, lines, online, signer};
use crate::common;
use crate::common::movement::PATIENCE;
use crate::common::worlds::{join, messages_until, seen};
use common::clients::only;
use common::plugins;

#[tokio::test]
async fn a_plugin_removes_a_signed_message_from_every_chat() {
    let stub = StubSessionService::start().await.unwrap();
    let cache = common::user_cache();
    let extra = format!("user-cache-file = {cache:?}\n{}", online(&stub));
    let instance = plugins::start(&only("test:chat"), &extra).await;
    clock::sleep(Duration::from_secs(1)).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    lines(&mut ann, 0).await;
    ann.say("rude").await.unwrap();
    let rude = "[gold][Ann] rude";
    let said = [line(ChatKind::Signed, rude, Some(ANN))];
    assert_eq!(lines(&mut ann, 1).await, said);
    assert_eq!(lines(&mut bob, 1).await, said);
    bob.command("unsay").await.unwrap();
    let removed = [line(ChatKind::Deleted, rude, Some(ANN))];
    assert_eq!(lines(&mut ann, 1).await, removed);
    assert_eq!(lines(&mut bob, 1).await, removed);
    // The chain and the acknowledgements go on.
    bob.say("better").await.unwrap();
    let better = [line(ChatKind::Signed, "[gold][Bob] better", Some(BOB))];
    assert_eq!(lines(&mut ann, 1).await, better);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unsigned_or_unknown_message_is_refused_with_the_reason() {
    let instance = plugins::start(&only("test:chat"), "").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("hi").await.unwrap();
    seen(&mut ann, 800).await;
    for (typed, why) in [
        ("unsay", "the message is not signed"),
        (
            "unsay 00000000-0000-0000-0000-000000000001",
            "the message is unknown or too old",
        ),
    ] {
        ann.command(typed).await.unwrap();
        let refused = format!("[red]{why}");
        let said = messages_until(&mut ann, &refused, PATIENCE).await;
        assert_eq!(said.last(), Some(&refused), "{said:?}");
    }
    instance.shutdown().await;
}
