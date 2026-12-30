//! `host:display`: a plugin sets the links of the pause menu, for one player
//! or for everyone, without a reconnect (ADR-0381).

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen, seen_until};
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

/// The link lists among what the client saw.
fn lists(seen: &[Seen]) -> Vec<Links> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::ServerLinks(l) => Some(l.clone()),
            _ => None,
        })
        .collect()
}

async fn no_links(client: &mut TestClient, ms: u64) {
    nothing_for(client, ms, |s| matches!(s, Seen::ServerLinks(_))).await;
}

/// Waits for the next list of links, which is `want`, and then for no other.
async fn gets(client: &mut TestClient, want: &Links) {
    let got = seen_until(client, |_, got| !lists(got).is_empty()).await;
    assert_eq!(lists(&got), std::slice::from_ref(want));
    no_links(client, 500).await;
}

#[tokio::test]
async fn each_player_gets_their_own_links_and_they_win_over_everyones() {
    let config = format!("{CONFIG}\n{TWO_WORLDS}");
    let instance = plugins::start(&only("test:links"), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 300).await;
    seen(&mut bob, 100).await;

    ann.say("own https://ann.test").await.unwrap();
    gets(&mut ann, &own("https://ann.test")).await;
    bob.say("own https://bob.test").await.unwrap();
    gets(&mut bob, &own("https://bob.test")).await;
    no_links(&mut ann, 100).await;

    // Bob keeps their own; a player who joins later gets everyone's.
    ann.say("all https://vote.test").await.unwrap();
    let (mut cat, _) = join(&instance, "Cat").await;
    let vote = links(&[("Vote", "https://vote.test")]);
    gets(&mut cat, &vote).await;
    no_links(&mut bob, 500).await;

    ann.say("clear").await.unwrap();
    gets(&mut ann, &vote).await;
    ann.say("clear-all").await.unwrap();
    let config_links = links(&[("Status", "https://config.test")]);
    gets(&mut ann, &config_links).await;

    ann.say("own ftp://ann.test").await.unwrap();
    let refused = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("http or https"));
    let got = seen_until(&mut ann, |_, got| got.iter().any(refused)).await;
    assert!(got.iter().any(refused), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_config_links_come_back_when_the_plugin_is_removed() {
    let dir = only("test:links");
    let config = format!("{CONFIG}\n{TWO_WORLDS}");
    let instance = plugins::start(&dir, &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("own https://ann.test").await.unwrap();
    gets(&mut ann, &own("https://ann.test")).await;
    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let config_links = links(&[("Status", "https://config.test")]);
    gets(&mut ann, &config_links).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn links_set_in_the_call_that_pauses_the_plugin_stay() {
    let config = format!("{CONFIG}\n{TWO_WORLDS}\n[plugin-limits]\ntraps-before-pause = 1\n");
    let instance = plugins::start(&only("test:links"), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.say("boom https://vote.test").await.unwrap();
    // A paused plugin keeps what it made (ADR-0663).
    gets(&mut ann, &links(&[("Vote", "https://vote.test")])).await;
    instance.shutdown().await;
}
