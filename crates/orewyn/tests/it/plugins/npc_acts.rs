//! `host:npcs` beyond standing there: an NPC is clicked, dressed and animated
//! (ADR i0530).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, next_seen, others_until};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The entity that the client shows the NPC as, once it does.
async fn npc_of(client: &mut TestClient) -> i32 {
    let spawned = |o: &Other| match o {
        // Another player would have a lower ID than any NPC spawn here.
        Other::Spawned { id, position, .. } if position.0.to_bits() == 2.5_f64.to_bits() => {
            Some(*id)
        }
        _ => None,
    };
    let seen = others_until(client, |seen| seen.iter().any(|o| spawned(o).is_some())).await;
    seen.iter().find_map(spawned).expect("the NPC spawns")
}

/// The slots of the NPC that the client was told about, and whether each is filled.
fn slots(seen: &[Other], npc: i32) -> Vec<(u8, bool)> {
    let mut slots: Vec<(u8, bool)> = seen
        .iter()
        .filter_map(|o| match o {
            Other::Equipped { id, slots } if *id == npc => Some(slots),
            _ => None,
        })
        .flatten()
        .map(|(slot, item)| (*slot, item.is_some()))
        .collect();
    slots.sort_unstable();
    slots
}

/// Whether a team that hides name tags got the name `Actor`.
fn hides_name(seen: &[Other]) -> bool {
    seen.iter().any(|o| {
        let Other::Teamed(team) = o else {
            return false;
        };
        matches!(&**team, Seen::Team { members, rules: Some((tags, ..)), .. }
            if tags == "Never" && *members == ["Actor"])
    })
}

fn shows_name_again(seen: &[Other]) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Teamed(team) if matches!(&**team, Seen::TeamRemoved(_))))
}

fn head(seen: &[Other], npc: i32) -> Option<f32> {
    seen.iter().rev().find_map(|o| match o {
        Other::HeadTurned(id, yaw) if *id == npc => Some(*yaw),
        _ => None,
    })
}

#[tokio::test]
async fn a_click_on_an_npc_reaches_the_plugin_with_the_hand() {
    // `TWO_WORLDS` has its players in spectator mode, which uses nothing.
    let survival = TWO_WORLDS.replace("spectator", "survival");
    for scope in SCOPES {
        let instance = plugins::start(&only("test:npc-acts", scope), &survival).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let npc = npc_of(&mut ann).await;
        ann.attack(npc).await.unwrap();
        assert_eq!(
            next_seen(&mut ann).await,
            Seen::Message("test:npc-acts 1 Hand::Main true".into()),
            "{scope}"
        );
        ann.use_entity(npc, InteractionHand::OffHand).await.unwrap();
        assert_eq!(
            next_seen(&mut ann).await,
            Seen::Message("test:npc-acts 1 Hand::Off false".into()),
            "{scope}"
        );
        // Out of reach: a client that claims a click from there is not believed.
        ann.move_to(40.5, 64.0, 0.5).await.unwrap();
        ann.attack(npc).await.unwrap();
        let heard = ann.next_seen(Duration::from_millis(500)).await.unwrap();
        assert!(!matches!(heard, Some(Seen::Message(_))), "{heard:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_spectator_clicks_no_npc() {
    let instance = plugins::start(&only("test:npc-acts", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let npc = npc_of(&mut ann).await;
    ann.attack(npc).await.unwrap();
    let heard = ann.next_seen(Duration::from_millis(500)).await.unwrap();
    assert!(!matches!(heard, Some(Seen::Message(_))), "{heard:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_npc_is_dressed_and_loses_its_name_for_those_who_see_it() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:npc-acts", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let npc = npc_of(&mut ann).await;
        ann.command("act dress").await.unwrap();
        let seen = others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
        assert_eq!(
            slots(&seen, npc),
            [(0, true), (5, true)],
            "{scope}: {seen:?}"
        );
        ann.command("act undress").await.unwrap();
        let seen = others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
        assert_eq!(
            slots(&seen, npc),
            [(0, false), (5, false)],
            "{scope}: {seen:?}"
        );
        ann.command("act dress").await.unwrap();
        others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
        // The same items in another order change nothing, and nobody is dropped.
        ann.command("act redress").await.unwrap();
        let seen = ann.others_for(Duration::from_millis(400)).await.unwrap();
        assert!(slots(&seen, npc).is_empty(), "{scope}: {seen:?}");
        ann.command("act nameless").await.unwrap();
        let seen = others_until(&mut ann, hides_name).await;
        assert!(hides_name(&seen), "{scope}: {seen:?}");
        // One who comes later sees it as it is now.
        let (mut bob, _) = join(&instance, "Bob").await;
        let worn = |s: &[Other]| {
            s.iter().any(|o| {
                matches!(o, Other::Equipped { slots, .. }
                    if slots.iter().filter(|(_, item)| item.is_some()).count() == 2)
            })
        };
        let seen = others_until(&mut bob, |s| worn(s) && hides_name(s)).await;
        assert!(worn(&seen) && hides_name(&seen), "{scope}: {seen:?}");
        ann.command("act named").await.unwrap();
        let seen = others_until(&mut ann, shows_name_again).await;
        assert!(shows_name_again(&seen), "{scope}: {seen:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn an_npc_swings_flashes_and_looks_at_each_viewer_of_its_own() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:npc-acts", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let npc = npc_of(&mut ann).await;
        let (mut bob, _) = join(&instance, "Bob").await;
        let at_bob = npc_of(&mut bob).await;
        ann.command("act play").await.unwrap();
        let swung = Other::Swung {
            id: npc,
            off_hand: true,
        };
        let seen = others_until(&mut ann, |s| {
            s.contains(&swung) && s.contains(&Other::Damaged(npc))
        })
        .await;
        assert!(seen.contains(&swung), "{scope}: {seen:?}");
        assert!(seen.contains(&Other::Damaged(npc)), "{scope}: {seen:?}");
        ann.command("act east").await.unwrap();
        bob.command("act west").await.unwrap();
        let seen = others_until(&mut ann, |s| head(s, npc).is_some()).await;
        assert_eq!(head(&seen, npc), Some(270.0), "{scope}: {seen:?}");
        let seen = others_until(&mut bob, |s| head(s, at_bob).is_some()).await;
        assert_eq!(head(&seen, at_bob), Some(90.0), "{scope}: {seen:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_viewer_with_no_signed_skin_keeps_the_skin_of_the_npc() {
    let instance = plugins::start(&only("test:npc-acts", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    npc_of(&mut ann).await;
    ann.command("act mirror").await.unwrap();
    let relisted = |s: &[Other]| {
        s.iter().any(|o| {
            matches!(o, Other::Listed { name: Some(name), skin: Some((value, _)), .. }
                if name == "Actor" && value == "c2tpbg==")
        })
    };
    let seen = others_until(&mut ann, relisted).await;
    assert!(relisted(&seen), "{seen:?}");
    instance.shutdown().await;
}
