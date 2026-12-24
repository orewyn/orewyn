//! Hiding players, NPCs and entities from chosen viewers (ADR i0516).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod outline;

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::lists::run;
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{Other, Seen, TestClient};

async fn others(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_millis(600)).await.unwrap()
}

/// The entity ID of the last spawn of `who`.
fn spawned(got: &[Other], who: Uuid) -> Option<i32> {
    got.iter().rev().find_map(|o| match o {
        Other::Spawned { id, uuid, .. } if *uuid == who => Some(*id),
        _ => None,
    })
}

/// The entity ID of what appeared at `x`.
fn spawned_at(got: &[Other], x: f64) -> Option<i32> {
    got.iter().rev().find_map(|o| match o {
        Other::Spawned { id, position, .. } if position.0.to_bits() == x.to_bits() => Some(*id),
        _ => None,
    })
}

fn removed(got: &[Other], id: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
}

fn unlisted(got: &[Other], who: Uuid) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Unlisted(ids) if ids.contains(&who)))
}

fn listed(got: &[Other], who: Uuid) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Listed { uuid, .. } if *uuid == who))
}

/// The entities whose sounds arrived.
async fn heard(client: &mut TestClient) -> Vec<i32> {
    let got = seen(client, 600).await;
    got.iter()
        .filter_map(|s| match s {
            Seen::EntitySound { entity, .. } => Some(*entity),
            _ => None,
        })
        .collect()
}

/// Ann, Bob and Carl, with what Ann calls Bob and Carl.
async fn three(instance: &Instance) -> ([TestClient; 3], [i32; 2]) {
    let (mut ann, _) = join(instance, "Ann").await;
    let (mut bob, _) = join(instance, "Bob").await;
    let (mut carl, _) = join(instance, "Carl").await;
    let got = others(&mut ann).await;
    let ids = ["Bob", "Carl"].map(|n| spawned(&got, offline_uuid(n)).unwrap());
    others(&mut bob).await;
    others(&mut carl).await;
    ([ann, bob, carl], ids)
}

#[tokio::test]
async fn a_hidden_player_is_lost_to_one_viewer_also_after_it_reconnects() {
    for scope in SCOPES {
        let dir = only("test:hide", scope);
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let ([mut ann, mut bob, mut carl], [bob_id, carl_id]) = three(&instance).await;
        let b = offline_uuid("Bob");

        ann.command("vis hide Bob").await.unwrap();
        let got = others(&mut ann).await;
        assert!(removed(&got, bob_id), "{scope}: {got:?}");
        assert!(!unlisted(&got, b), "{scope}: the tab entry stays: {got:?}");
        let got = others(&mut carl).await;
        assert!(
            !removed(&got, bob_id),
            "{scope}: the other keeps it: {got:?}"
        );

        ann.command("vis sound Bob").await.unwrap();
        assert_eq!(heard(&mut ann).await, Vec::<i32>::new(), "{scope}");
        ann.command("vis sound Carl").await.unwrap();
        assert_eq!(heard(&mut ann).await, [carl_id], "{scope}");

        drop(bob);
        let got = others(&mut ann).await;
        assert!(unlisted(&got, b), "{scope}: {got:?}");
        (bob, _) = join(&instance, "Bob").await;
        let got = others(&mut ann).await;
        assert!(listed(&got, b), "{scope}: {got:?}");
        assert_eq!(spawned(&got, b), None, "{scope}: {got:?}");
        let got = others(&mut carl).await;
        assert!(spawned(&got, b).is_some(), "{scope}: {got:?}");

        ann.command("vis show Bob").await.unwrap();
        let got = others(&mut ann).await;
        let bob_id = spawned(&got, b).unwrap();

        ann.command("vis unlist Bob").await.unwrap();
        let got = others(&mut ann).await;
        assert!(removed(&got, bob_id), "{scope}: {got:?}");
        assert!(unlisted(&got, b), "{scope}: {got:?}");

        // Without its package, the next reload removes the plugin and what it hid.
        std::fs::remove_dir_all(&dir.path).unwrap();
        let got = ann.others_for(Duration::from_secs(4)).await.unwrap();
        assert!(listed(&got, b), "{scope}: {got:?}");
        assert!(spawned(&got, b).is_some(), "{scope}: {got:?}");
        drop(bob);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_player_hidden_from_all_is_not_seen_by_those_who_join_later() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:hide", scope), TWO_WORLDS).await;
        let ([mut ann, mut bob, _carl], _) = three(&instance).await;
        let a = offline_uuid("Ann");

        ann.command("vis vanish").await.unwrap();
        let got = others(&mut bob).await;
        assert!(unlisted(&got, a), "{scope}: {got:?}");
        assert!(
            got.iter().any(|o| matches!(o, Other::Removed(_))),
            "{scope}: {got:?}"
        );
        let (mut dave, _) = join(&instance, "Dave").await;
        let got = others(&mut dave).await;
        assert!(!listed(&got, a), "{scope}: {got:?}");
        assert_eq!(spawned(&got, a), None, "{scope}: {got:?}");

        others(&mut bob).await;
        ann.command("vis back").await.unwrap();
        for client in [&mut bob, &mut dave] {
            let got = others(client).await;
            assert!(listed(&got, a), "{scope}: {got:?}");
            assert!(spawned(&got, a).is_some(), "{scope}: {got:?}");
        }
        instance.shutdown().await;
    }
}

/// What `/list` answers, and the names that `/msg` completes to.
async fn named(client: &mut TestClient) -> (Vec<Seen>, Vec<Seen>) {
    let list = run(client, "list").await;
    client.complete("/msg ").await.unwrap();
    (list, seen(client, 600).await)
}

/// [`named`] as a client that is told of `names` sees it.
fn told(names: &[&str]) -> (Vec<Seen>, Vec<Seen>) {
    let all = names.join(", ");
    let count = names.len();
    let list = format!("There are {count} of a max of 20 players online: {all}");
    let selectors = ["@a", "@p", "@s"];
    let items = selectors.iter().chain(names).map(|s| (*s).to_owned());
    let found = Seen::Suggestions(5, 0, items.collect());
    (vec![message(&list)], vec![found])
}

#[tokio::test]
async fn an_unlisted_player_is_not_named_to_the_viewer() {
    let rcon = "\n[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    for scope in SCOPES {
        // Each client waits while another one asks, longer than the worlds give it to
        // answer a keep-alive.
        let worlds = TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000");
        let extra = format!("{worlds}{rcon}");
        let instance = plugins::start(&only("test:hide", scope), &extra).await;
        let ([mut ann, _bob, mut carl], _) = three(&instance).await;
        let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
        assert!(console.login("eight888").await.unwrap());
        let everyone = told(&["Ann", "Bob", "Carl"]);

        ann.command("vis hide Bob").await.unwrap();
        others(&mut ann).await;
        assert_eq!(named(&mut ann).await, everyone, "{scope}: keeps its entry");

        ann.command("vis unlist Bob").await.unwrap();
        others(&mut ann).await;
        assert_eq!(named(&mut ann).await, told(&["Ann", "Carl"]), "{scope}");
        assert_eq!(named(&mut carl).await, everyone, "{scope}");
        let said = console.run("list").await;
        assert!(said.ends_with("online: Ann, Bob, Carl"), "{scope}: {said}");

        // Hidden from all, a player is still told of itself.
        ann.command("vis vanish").await.unwrap();
        others(&mut carl).await;
        assert_eq!(named(&mut carl).await, told(&["Bob", "Carl"]), "{scope}");
        assert_eq!(named(&mut ann).await, told(&["Ann", "Carl"]), "{scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn npcs_and_entities_are_hidden_from_chosen_viewers() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:hide", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        others(&mut ann).await;
        others(&mut bob).await;
        ann.command("vis spawn").await.unwrap();
        let [of_ann, of_bob] = [others(&mut ann).await, others(&mut bob).await];
        let ids = |got: &[Other]| [2.5, -1.5].map(|x| spawned_at(got, x).unwrap());

        ann.command("vis mine").await.unwrap();
        let got = others(&mut bob).await;
        for id in ids(&of_bob) {
            assert!(removed(&got, id), "{scope}: {got:?}");
        }
        let got = others(&mut ann).await;
        for id in ids(&of_ann) {
            assert!(!removed(&got, id), "{scope}: {got:?}");
        }

        ann.command("vis things").await.unwrap();
        let got = others(&mut ann).await;
        for id in ids(&of_ann) {
            assert!(removed(&got, id), "{scope}: {got:?}");
        }
        instance.shutdown().await;
    }
}
