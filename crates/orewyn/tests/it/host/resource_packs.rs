//! `host:display`: a plugin offers resource packs in play, hears what the
//! client does with them and removes them (ADR i0442).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::ResourcePackAction;
use orewyn::tools::testclient::{PackShown, Seen, TestClient};
use uuid::Uuid;

async fn seen(client: &mut TestClient, ms: u64) -> Vec<Seen> {
    client.seen_for(Duration::from_millis(ms)).await.unwrap()
}

/// The ID and URL of each pack offered, in order.
fn offers(seen: &[Seen]) -> Vec<(Uuid, String)> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Pack(PackShown::Push { id, url, .. }) => Some((*id, url.clone())),
            _ => None,
        })
        .collect()
}

fn said(seen: &[Seen]) -> Vec<String> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

/// Ann in an instance with the test plugin at `scope`, offered two packs.
async fn offered(scope: &str) -> (Instance, TestClient, [Uuid; 2]) {
    let instance = plugins::start(&only("test:packs", scope), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("two").await.unwrap();
    let pushed = seen(&mut ann, 500).await;
    let [(first, a), (second, b)] = offers(&pushed)[..].to_vec().try_into().unwrap();
    assert_eq!(
        (a.as_str(), b.as_str()),
        ("https://a.test/a.zip", "https://b.test/b.zip")
    );
    assert_ne!(first, second);
    let needed = |s: &Seen| matches!(s, Seen::Pack(PackShown::Push { required: true, prompt: Some(p), .. }) if p == "For this arena");
    assert!(pushed.iter().any(needed), "{scope}: {pushed:?}");
    (instance, ann, [first, second])
}

#[tokio::test]
async fn each_status_of_two_packs_reaches_the_plugin() {
    use ResourcePackAction as A;
    for scope in SCOPES {
        let (instance, mut ann, [first, second]) = offered(scope).await;
        for action in [
            A::Accepted,
            A::Downloaded,
            A::SuccessfullyLoaded,
            A::FailedDownload,
            A::InvalidUrl,
            A::FailedReload,
            A::Discarded,
        ] {
            ann.answer_pack(first, action).await.unwrap();
        }
        // A pack that nobody sent says nothing.
        let unknown = Uuid::from_u128(7);
        ann.answer_pack(unknown, A::Accepted).await.unwrap();
        ann.answer_pack(second, A::SuccessfullyLoaded)
            .await
            .unwrap();
        let expected = [
            "pack 0 Accepted",
            "pack 0 Downloaded",
            "pack 0 Loaded",
            "pack 0 FailedDownload",
            "pack 0 InvalidUrl",
            "pack 0 FailedReload",
            "pack 0 Discarded",
            "pack 1 Loaded",
        ];
        assert_eq!(said(&seen(&mut ann, 800).await), expected, "{scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_pack_is_removed_and_a_required_one_cannot_be_declined() {
    use ResourcePackAction as A;
    for scope in SCOPES {
        let (instance, mut ann, [first, second]) = offered(scope).await;
        ann.say("drop 0").await.unwrap();
        let popped = seen(&mut ann, 500).await;
        assert!(
            popped.contains(&Seen::Pack(PackShown::Pop(Some(first)))),
            "{scope}: {popped:?}"
        );
        ann.answer_pack(first, A::Discarded).await.unwrap();
        ann.answer_pack(first, A::Accepted).await.unwrap();
        let heard = said(&seen(&mut ann, 500).await);
        assert_eq!(heard, ["pack 0 Discarded"], "{scope}: once");
        // Nothing left to remove.
        ann.say("drop 0").await.unwrap();
        let again = seen(&mut ann, 300).await;
        assert!(
            !again
                .iter()
                .any(|s| matches!(s, Seen::Pack(PackShown::Pop(_))))
        );

        ann.say("http").await.unwrap();
        let refused = seen(&mut ann, 500).await;
        assert!(offers(&refused).is_empty(), "{scope}");
        assert!(
            said(&refused).iter().any(|m| m.contains("https")),
            "{scope}: {refused:?}"
        );

        // The player needs pack 1: to decline it ends the connection.
        ann.answer_pack(second, A::Declined).await.unwrap();
        let end = seen(&mut ann, 800).await;
        assert!(
            end.iter().any(|s| matches!(s, Seen::Disconnected(_))),
            "{scope}: {end:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn the_packs_go_with_the_plugin_that_is_removed() {
    let dir = only("test:packs", SCOPES[1]);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("two").await.unwrap();
    let ids: Vec<Uuid> = offers(&seen(&mut ann, 500).await)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    std::fs::remove_dir_all(&dir.path).unwrap();
    let after = seen(&mut ann, 4000).await;
    for id in ids {
        assert!(
            after.contains(&Seen::Pack(PackShown::Pop(Some(id)))),
            "{after:?}"
        );
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_offered_in_the_call_that_disables_the_plugin_does_not_stay() {
    let config = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-disable = 1\n");
    let instance = plugins::start(&only("test:packs", ""), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("boom").await.unwrap();
    assert!(offers(&seen(&mut ann, 600).await).is_empty());
    instance.shutdown().await;
}
