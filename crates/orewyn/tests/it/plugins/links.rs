//! `host:display`: a plugin sets the links of the pause menu, for one player
//! or for everyone, without a reconnect (ADR i0539).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::{Seen, TestClient};

const CONFIG: &str = "join.server-links = { status = \"https://config.test\" }";

type Links = Vec<(String, String)>;

fn links(of: &[(&str, &str)]) -> Links {
    of.iter()
        .map(|(l, u)| ((*l).to_owned(), (*u).to_owned()))
        .collect()
}

fn own(url: &str) -> Links {
    links(&[("Website", url), ("My page", url)])
}

/// The link lists that arrive in the next moments.
async fn sent(client: &mut TestClient, ms: u64) -> Vec<Links> {
    let seen = client.seen_for(Duration::from_millis(ms)).await.unwrap();
    seen.into_iter()
        .filter_map(|s| match s {
            Seen::ServerLinks(l) => Some(l),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn each_player_gets_their_own_links_and_they_win_over_everyones() {
    for scope in SCOPES {
        let config = format!("{CONFIG}\n{TWO_WORLDS}");
        let instance = plugins::start(&only("test:links", scope), &config).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        sent(&mut ann, 300).await;
        sent(&mut bob, 100).await;

        ann.say("own https://ann.test").await.unwrap();
        assert_eq!(
            sent(&mut ann, 500).await,
            [own("https://ann.test")],
            "{scope}"
        );
        bob.say("own https://bob.test").await.unwrap();
        assert_eq!(
            sent(&mut bob, 500).await,
            [own("https://bob.test")],
            "{scope}"
        );
        assert!(sent(&mut ann, 100).await.is_empty(), "{scope}");

        // Bob keeps their own; a player who joins later gets everyone's.
        ann.say("all https://vote.test").await.unwrap();
        assert!(sent(&mut bob, 500).await.is_empty(), "{scope}");
        let (mut cat, _) = join(&instance, "Cat").await;
        let vote = links(&[("Vote", "https://vote.test")]);
        assert_eq!(
            sent(&mut cat, 500).await,
            std::slice::from_ref(&vote),
            "{scope}"
        );

        ann.say("clear").await.unwrap();
        assert_eq!(sent(&mut ann, 500).await, [vote], "{scope}");
        ann.say("clear-all").await.unwrap();
        let config_links = links(&[("Status", "https://config.test")]);
        assert_eq!(sent(&mut ann, 500).await, [config_links], "{scope}");

        ann.say("own ftp://ann.test").await.unwrap();
        let seen = ann.seen_for(Duration::from_millis(500)).await.unwrap();
        assert!(
            seen.iter()
                .any(|s| matches!(s, Seen::Message(m) if m.contains("http or https"))),
            "{scope}: {seen:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn the_config_links_come_back_when_the_plugin_is_removed() {
    let dir = only("test:links", SCOPES[1]);
    let config = format!("{CONFIG}\n{TWO_WORLDS}");
    let instance = plugins::start(&dir, &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    sent(&mut ann, 300).await;
    ann.say("own https://ann.test").await.unwrap();
    assert_eq!(sent(&mut ann, 500).await, [own("https://ann.test")]);
    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let config_links = links(&[("Status", "https://config.test")]);
    assert_eq!(sent(&mut ann, 4000).await, [config_links]);
    instance.shutdown().await;
}

#[tokio::test]
async fn links_set_in_the_call_that_disables_the_plugin_do_not_stay() {
    let config = format!("{CONFIG}\n{TWO_WORLDS}\n[plugin-limits]\ntraps-before-disable = 1\n");
    let instance = plugins::start(&only("test:links", ""), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    sent(&mut ann, 300).await;
    ann.say("boom https://vote.test").await.unwrap();
    assert!(sent(&mut ann, 600).await.is_empty());
    instance.shutdown().await;
}
