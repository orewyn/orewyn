//! `host:npcs`: a plugin spawns a player NPC, moves it, renames it and removes
//! it (ADR 0485).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, next_seen, others_until};
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, Pose};
use orewyn::tools::testclient::{Other, Seen};

/// The name, list flag and skin of each new profile.
fn profiles(seen: &[Other]) -> Vec<(&str, Option<bool>, bool)> {
    let skin = ("c2tpbg==".to_owned(), Some("c2lnbmVk".to_owned()));
    seen.iter()
        .filter_map(|o| match o {
            Other::Listed {
                name: Some(n),
                listed,
                skin: s,
                ..
            } => Some((n.as_str(), *listed, s.as_ref() == Some(&skin))),
            _ => None,
        })
        .collect()
}

fn spawns(seen: &[Other]) -> Vec<(i32, (f64, f64, f64))> {
    seen.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, position, .. } => Some((*id, *position)),
            _ => None,
        })
        .collect()
}

/// Whether the entity `npc` was shown sneaking: the shared flags and the pose.
fn sneaks(seen: &[Other], npc: i32) -> bool {
    let flags = (0, EntityDataValue::Byte { value: 2 });
    let pose = EntityDataValue::Pose {
        value: Pose::Crouching,
    };
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values }
            if *id == npc && values.contains(&flags) && values.contains(&(6, pose.clone())))
    })
}

#[tokio::test]
async fn a_plugin_spawns_moves_renames_and_removes_an_npc() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:npc", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            next_seen(&mut ann).await,
            Seen::Message(
                "an NPC name has 1 to 16 characters, none of them a control character".into()
            )
        );
        assert_eq!(
            next_seen(&mut ann).await,
            Seen::Message("1256: a plugin has at most 256 NPCs".into())
        );
        // Until the script of the plugin has taken both NPCs away again.
        let seen = others_until(&mut ann, |seen| {
            let gone = |o: &&Other| matches!(o, Other::Removed(_) | Other::Unlisted(_));
            seen.iter().filter(gone).count() >= 4
        })
        .await;
        assert_eq!(
            profiles(&seen),
            [("Guide", Some(false), true), ("Keeper", Some(false), true)],
            "{scope}: {seen:?}"
        );
        let [(first, at), (second, again)] = spawns(&seen)[..] else {
            panic!("{scope}: not two spawns: {seen:?}");
        };
        assert_eq!((at, again), ((2.5, 64.0, 0.5), (2.5, 64.0, 3.5)));
        assert!(seen.contains(&Other::Moved {
            id: first,
            position: (2.5, 64.0, 3.5),
            rotation: (90.0, 0.0),
        }));
        assert!(sneaks(&seen, first), "{scope}: {seen:?}");
        // The rename takes the first entity away, the removal the second.
        for id in [first, second] {
            assert!(
                seen.contains(&Other::Removed(vec![id])),
                "{scope}: {seen:?}"
            );
        }
        assert_eq!(
            seen.iter()
                .filter(|o| matches!(o, Other::Unlisted(_)))
                .count(),
            2
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_player_who_joins_later_sees_the_npc() {
    let instance = plugins::start(&only("test:npc", SCOPES[1]), TWO_WORLDS).await;
    let (_ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let seen = bob.others_for(Duration::from_millis(400)).await.unwrap();
    assert!(profiles(&seen).iter().any(|p| p.0 == "Guide"), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_removed_plugin_takes_its_npcs_along() {
    const STAYS: (f64, f64, f64) = (2.5, 64.0, 5.5);
    let dir = only("test:npc", SCOPES[1]);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The script of the plugin removes its own NPC, but never this one.
    ann.command("npc stay").await.unwrap();
    let staying = |seen: &[Other]| spawns(seen).into_iter().find(|s| s.1 == STAYS);
    let seen = others_until(&mut ann, |seen| staying(seen).is_some()).await;
    let (id, _) = staying(&seen).unwrap_or_else(|| panic!("no NPC: {seen:?}"));
    let removed = Other::Removed(vec![id]);
    assert!(!seen.contains(&removed), "{seen:?}");
    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let seen = others_until(&mut ann, |seen| seen.contains(&removed)).await;
    assert!(seen.contains(&removed), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_npc_asked_in_the_call_that_disables_the_plugin_does_not_stay() {
    let limit = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-disable = 1\n");
    let instance = plugins::start(&only("test:npc", ""), &limit).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.others_for(Duration::from_millis(400)).await.unwrap();
    ann.command("npc boom").await.unwrap();
    let seen = ann.others_for(Duration::from_millis(600)).await.unwrap();
    assert!(profiles(&seen).iter().all(|p| p.0 != "Boomer"), "{seen:?}");
    instance.shutdown().await;
}
