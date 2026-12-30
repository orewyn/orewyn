//! `host:npcs` beyond standing there: an NPC is dressed and animated (ADR-0376).
//! Hits and uses of one are in `melee/hits.rs`.

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, no_others_for, others_until};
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
async fn an_npc_is_dressed_and_loses_its_name_for_those_who_see_it() {
    let instance = plugins::start(&only("test:npc-acts"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let npc = npc_of(&mut ann).await;
    ann.command("act dress").await.unwrap();
    let seen = others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
    assert_eq!(slots(&seen, npc), [(0, true), (5, true)], "{seen:?}");
    ann.command("act undress").await.unwrap();
    let seen = others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
    assert_eq!(slots(&seen, npc), [(0, false), (5, false)], "{seen:?}");
    ann.command("act dress").await.unwrap();
    others_until(&mut ann, |s| slots(s, npc).len() >= 2).await;
    // The same items in another order change nothing, and nobody is dropped.
    ann.command("act redress").await.unwrap();
    let dressed = |o: &Other| matches!(o, Other::Equipped { id, .. } if *id == npc);
    let mut unchanged = no_others_for(&mut ann, 400, dressed).await;
    ann.command("act nameless").await.unwrap();
    let seen = others_until(&mut ann, hides_name).await;
    assert!(hides_name(&seen), "{seen:?}");
    // Nor did the redress change them while the next act was on its way.
    unchanged.extend(seen);
    assert!(slots(&unchanged, npc).is_empty(), "{unchanged:?}");
    // One who comes later sees it as it is now.
    let (mut bob, _) = join(&instance, "Bob").await;
    let worn = |s: &[Other]| {
        s.iter().any(|o| {
            matches!(o, Other::Equipped { slots, .. }
                    if slots.iter().filter(|(_, item)| item.is_some()).count() == 2)
        })
    };
    let seen = others_until(&mut bob, |s| worn(s) && hides_name(s)).await;
    assert!(worn(&seen) && hides_name(&seen), "{seen:?}");
    ann.command("act named").await.unwrap();
    let seen = others_until(&mut ann, shows_name_again).await;
    assert!(shows_name_again(&seen), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_npc_swings_flashes_and_looks_at_each_viewer_of_its_own() {
    let instance = plugins::start(&only("test:npc-acts"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let npc = npc_of(&mut ann).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let at_bob = npc_of(&mut bob).await;
    ann.command("act play").await.unwrap();
    let swung = Other::Swung {
        id: npc,
        off_hand: true,
        animation: 1,
        duration: 6,
    };
    let seen = others_until(&mut ann, |s| {
        s.contains(&swung) && s.contains(&Other::Damaged(npc))
    })
    .await;
    assert!(seen.contains(&swung), "{seen:?}");
    assert!(seen.contains(&Other::Damaged(npc)), "{seen:?}");
    ann.command("act east").await.unwrap();
    bob.command("act west").await.unwrap();
    let seen = others_until(&mut ann, |s| head(s, npc).is_some()).await;
    assert_eq!(head(&seen, npc), Some(270.0), "{seen:?}");
    let seen = others_until(&mut bob, |s| head(s, at_bob).is_some()).await;
    assert_eq!(head(&seen, at_bob), Some(90.0), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_viewer_with_no_signed_skin_keeps_the_skin_of_the_npc() {
    let instance = plugins::start(&only("test:npc-acts"), TWO_WORLDS).await;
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
