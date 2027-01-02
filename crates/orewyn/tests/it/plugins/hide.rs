//! Hiding players, NPCs and entities from chosen viewers (ADR-0363).

mod disguise;
mod gear;
mod outline;

use crate::common;
use crate::common::clock::hurry;

use std::slice::from_ref;

use common::clients::only;
use common::mobs::removed;
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{
    TWO_WORLDS, hears_only, join, message, no_others_for, nothing_for, others_until, seen_until,
};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{Other, Seen, TestClient};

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

fn unlisted(got: &[Other], who: Uuid) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Unlisted(ids) if ids.contains(&who)))
}

fn listed(got: &[Other], who: Uuid) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Listed { uuid, .. } if *uuid == who))
}

/// What `client` sees of others up to the spawns of all of `names`.
async fn all_spawned(client: &mut TestClient, names: &[&str]) -> Vec<Other> {
    let all = |got: &[Other]| {
        names
            .iter()
            .all(|n| spawned(got, offline_uuid(n)).is_some())
    };
    let got = others_until(client, all).await;
    assert!(all(&got), "{names:?}: {got:?}");
    got
}

/// The entities whose sounds are among `got`.
fn heard(got: &[Seen]) -> Vec<i32> {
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
    let got = all_spawned(&mut ann, &["Bob", "Carl"]).await;
    let ids = ["Bob", "Carl"].map(|n| spawned(&got, offline_uuid(n)).unwrap());
    all_spawned(&mut bob, &["Ann", "Carl"]).await;
    all_spawned(&mut carl, &["Ann", "Bob"]).await;
    ([ann, bob, carl], ids)
}

#[tokio::test]
async fn a_hidden_player_is_lost_to_one_viewer_also_after_it_reconnects() {
    let dir = only("test:hide");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let ([mut ann, mut bob, mut carl], [bob_id, carl_id]) = three(&instance).await;
    let b = offline_uuid("Bob");

    ann.command("vis hide Bob").await.unwrap();
    let got = others_until(&mut ann, |got| removed(got, bob_id)).await;
    assert!(removed(&got, bob_id), "{got:?}");
    assert!(!unlisted(&got, b), "the tab entry stays: {got:?}");
    no_others_for(&mut ann, 600, |o| unlisted(from_ref(o), b)).await;
    // The other keeps it.
    no_others_for(&mut carl, 600, |o| removed(from_ref(o), bob_id)).await;

    // Commands run in turn: once Carl's sound is here, Bob's is not to come.
    ann.command("vis sound Bob").await.unwrap();
    ann.command("vis sound Carl").await.unwrap();
    let got = seen_until(&mut ann, |_, got| !heard(got).is_empty()).await;
    assert_eq!(heard(&got), [carl_id]);
    nothing_for(&mut ann, 600, |s| matches!(s, Seen::EntitySound { .. })).await;

    drop(bob);
    let got = others_until(&mut ann, |got| unlisted(got, b)).await;
    assert!(unlisted(&got, b), "{got:?}");
    (bob, _) = join(&instance, "Bob").await;
    let got = others_until(&mut ann, |got| listed(got, b)).await;
    assert!(listed(&got, b), "{got:?}");
    assert_eq!(spawned(&got, b), None, "{got:?}");
    no_others_for(&mut ann, 600, |o| spawned(from_ref(o), b).is_some()).await;
    all_spawned(&mut carl, &["Bob"]).await;

    ann.command("vis show Bob").await.unwrap();
    let got = all_spawned(&mut ann, &["Bob"]).await;
    let bob_id = spawned(&got, b).unwrap();

    ann.command("vis unlist Bob").await.unwrap();
    let gone = |got: &[Other]| removed(got, bob_id) && unlisted(got, b);
    let got = others_until(&mut ann, gone).await;
    assert!(removed(&got, bob_id), "{got:?}");
    assert!(unlisted(&got, b), "{got:?}");

    // Without its package, the next reload removes the plugin and what it hid.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let back = |got: &[Other]| listed(got, b) && spawned(got, b).is_some();
    let got = others_until(&mut ann, back).await;
    assert!(listed(&got, b), "{got:?}");
    assert!(spawned(&got, b).is_some(), "{got:?}");
    drop(bob);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_hidden_from_all_is_not_seen_by_those_who_join_later() {
    let instance = plugins::start(&only("test:hide"), TWO_WORLDS).await;
    let ([mut ann, mut bob, _carl], _) = three(&instance).await;
    let a = offline_uuid("Ann");

    ann.command("vis vanish").await.unwrap();
    let removes = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Removed(_)));
    let got = others_until(&mut bob, |got| unlisted(got, a) && removes(got)).await;
    assert!(unlisted(&got, a), "{got:?}");
    assert!(removes(&got), "{got:?}");
    let (mut dave, _) = join(&instance, "Dave").await;
    let got = all_spawned(&mut dave, &["Bob", "Carl"]).await;
    assert!(!listed(&got, a), "{got:?}");
    assert_eq!(spawned(&got, a), None, "{got:?}");
    let shown = |o: &Other| listed(from_ref(o), a) || spawned(from_ref(o), a).is_some();
    no_others_for(&mut dave, 600, shown).await;

    all_spawned(&mut bob, &["Dave"]).await;
    ann.command("vis back").await.unwrap();
    let back = |got: &[Other]| listed(got, a) && spawned(got, a).is_some();
    for client in [&mut bob, &mut dave] {
        let got = others_until(client, back).await;
        assert!(listed(&got, a), "{got:?}");
        assert!(spawned(&got, a).is_some(), "{got:?}");
    }
    instance.shutdown().await;
}

/// Asserts that `/list`, the completion of `/msg` and what a plugin is told name `names`
/// to the client.
async fn named(client: &mut TestClient, names: &[&str]) {
    let all = names.join(", ");
    let count = names.len();
    let list = format!("There are {count} of a max of 20 players online: {all}");
    client.command("list").await.unwrap();
    hears_only(client, &message(&list)).await;
    client.command("vis listed").await.unwrap();
    let listed = format!("listed {}", names.join(" "));
    hears_only(client, &message(&listed)).await;
    let selectors = ["@a", "@p", "@s"];
    let items = selectors.iter().chain(names).map(|s| (*s).to_owned());
    let found = Seen::Suggestions(5, 0, items.collect());
    client.complete("/msg ").await.unwrap();
    hears_only(client, &found).await;
}

#[tokio::test]
async fn an_unlisted_player_is_not_named_to_the_viewer() {
    hurry();
    let rcon = "\n[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    // Each client waits while another one asks, longer than the worlds give it to
    // answer a keep-alive.
    let worlds = TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000");
    let extra = format!("{worlds}{rcon}");
    let instance = plugins::start(&only("test:hide"), &extra).await;
    let ([mut ann, _bob, mut carl], [bob_id, _]) = three(&instance).await;
    let (a, b) = (offline_uuid("Ann"), offline_uuid("Bob"));
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let everyone = ["Ann", "Bob", "Carl"];

    ann.command("vis hide Bob").await.unwrap();
    others_until(&mut ann, |got| removed(got, bob_id)).await;
    // It keeps its entry.
    named(&mut ann, &everyone).await;

    ann.command("vis unlist Bob").await.unwrap();
    others_until(&mut ann, |got| unlisted(got, b)).await;
    named(&mut ann, &["Ann", "Carl"]).await;
    named(&mut carl, &everyone).await;
    let said = console.run("list").await;
    assert!(said.ends_with("online: Ann, Bob, Carl"), "{said}");
    let said = console.run("vis listed").await;
    assert_eq!(said, "listed Ann Bob Carl");

    // Hidden from all, a player is still told of itself.
    ann.command("vis vanish").await.unwrap();
    others_until(&mut carl, |got| unlisted(got, a)).await;
    named(&mut carl, &["Bob", "Carl"]).await;
    named(&mut ann, &["Ann", "Carl"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn npcs_and_entities_are_hidden_from_chosen_viewers() {
    let instance = plugins::start(&only("test:hide"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    all_spawned(&mut ann, &["Bob"]).await;
    all_spawned(&mut bob, &["Ann"]).await;
    ann.command("vis spawn").await.unwrap();
    let both = |got: &[Other]| [2.5, -1.5].iter().all(|&x| spawned_at(got, x).is_some());
    let of_ann = others_until(&mut ann, both).await;
    let of_bob = others_until(&mut bob, both).await;
    let ids = |got: &[Other]| [2.5, -1.5].map(|x| spawned_at(got, x).unwrap());
    let all_gone = |ids: [i32; 2]| move |got: &[Other]| ids.iter().all(|&id| removed(got, id));

    ann.command("vis mine").await.unwrap();
    let got = others_until(&mut bob, all_gone(ids(&of_bob))).await;
    for id in ids(&of_bob) {
        assert!(removed(&got, id), "{got:?}");
    }
    let kept = ids(&of_ann);
    let gone = |o: &Other| kept.iter().any(|&id| removed(from_ref(o), id));
    no_others_for(&mut ann, 600, gone).await;

    ann.command("vis things").await.unwrap();
    let got = others_until(&mut ann, all_gone(ids(&of_ann))).await;
    for id in ids(&of_ann) {
        assert!(removed(&got, id), "{got:?}");
    }
    instance.shutdown().await;
}
