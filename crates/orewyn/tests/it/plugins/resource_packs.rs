//! `host:display`: a plugin offers resource packs in play, hears what the
//! client does with them and removes them (ADR-0341).

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen, seen_until};
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::ResourcePackAction;
use orewyn::tools::testclient::{PackShown, Seen, TestClient};
use uuid::Uuid;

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

fn said_lines(seen: &[Seen], lines: usize) -> bool {
    said(seen).len() >= lines
}

fn removes(s: &Seen) -> bool {
    matches!(s, Seen::Pack(PackShown::Pop(_)))
}

/// Ann in an instance with the test plugin, offered two packs.
async fn offered() -> (Instance, TestClient, [Uuid; 2]) {
    let instance = plugins::start(&only("test:packs"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("two").await.unwrap();
    let pushed = seen_until(&mut ann, |_, got| offers(got).len() >= 2).await;
    let [(first, a), (second, b)] = offers(&pushed)[..].to_vec().try_into().unwrap();
    assert_eq!(
        (a.as_str(), b.as_str()),
        ("https://a.test/a.zip", "https://b.test/b.zip")
    );
    assert_ne!(first, second);
    let needed = |s: &Seen| matches!(s, Seen::Pack(PackShown::Push { required: true, prompt: Some(p), .. }) if p == "For this arena");
    assert!(pushed.iter().any(needed), "{pushed:?}");
    (instance, ann, [first, second])
}

#[tokio::test]
async fn each_status_of_two_packs_reaches_the_plugin() {
    use ResourcePackAction as A;
    let (instance, mut ann, [first, second]) = offered().await;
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
    let got = seen_until(&mut ann, |_, got| said_lines(got, expected.len())).await;
    assert_eq!(said(&got), expected);
    nothing_for(&mut ann, 800, |s| matches!(s, Seen::Message(_))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_is_removed_and_a_required_one_cannot_be_declined() {
    use ResourcePackAction as A;
    let (instance, mut ann, [first, second]) = offered().await;
    ann.say("drop 0").await.unwrap();
    let pop = Seen::Pack(PackShown::Pop(Some(first)));
    let popped = seen_until(&mut ann, |_, got| got.contains(&pop)).await;
    assert!(popped.contains(&pop), "{popped:?}");
    ann.answer_pack(first, A::Discarded).await.unwrap();
    ann.answer_pack(first, A::Accepted).await.unwrap();
    let heard = said(&seen_until(&mut ann, |_, got| said_lines(got, 1)).await);
    assert_eq!(heard, ["pack 0 Discarded"], "once");
    nothing_for(&mut ann, 500, |s| matches!(s, Seen::Message(_))).await;
    // Nothing left to remove.
    ann.say("drop 0").await.unwrap();
    nothing_for(&mut ann, 300, removes).await;

    ann.say("http").await.unwrap();
    let https = |got: &[Seen]| said(got).iter().any(|m| m.contains("https"));
    let refused = seen_until(&mut ann, |_, got| https(got)).await;
    assert!(offers(&refused).is_empty());
    assert!(!refused.iter().any(removes), "{refused:?}");
    let offered = |s: &Seen| removes(s) || matches!(s, Seen::Pack(PackShown::Push { .. }));
    nothing_for(&mut ann, 500, offered).await;
    assert!(https(&refused), "{refused:?}");

    // The player needs pack 1: to decline it ends the connection.
    ann.answer_pack(second, A::Declined).await.unwrap();
    let ends = |s: &Seen| matches!(s, Seen::Disconnected(_));
    let end = seen_until(&mut ann, |_, got| got.iter().any(ends)).await;
    assert!(end.iter().any(ends), "{end:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_packs_go_with_the_plugin_that_is_removed() {
    let dir = only("test:packs");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("two").await.unwrap();
    let pushed = seen_until(&mut ann, |_, got| offers(got).len() >= 2).await;
    let pops: Vec<Seen> = offers(&pushed)
        .into_iter()
        .map(|(id, _)| Seen::Pack(PackShown::Pop(Some(id))))
        .collect();
    std::fs::remove_dir_all(&dir.path).unwrap();
    let after = seen_until(&mut ann, |_, got| pops.iter().all(|p| got.contains(p))).await;
    for pop in &pops {
        assert!(after.contains(pop), "{after:?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_offered_in_the_call_that_pauses_the_plugin_stays() {
    let config = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-pause = 1\n");
    let instance = plugins::start(&only("test:packs"), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("boom").await.unwrap();
    // A paused plugin keeps what it made (ADR-0663).
    let got = seen_until(&mut ann, |_, got| !offers(got).is_empty()).await;
    assert!(!offers(&got).is_empty());
    instance.shutdown().await;
}
