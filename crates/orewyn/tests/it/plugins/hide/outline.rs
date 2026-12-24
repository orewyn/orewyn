//! Outlining players, NPCs and entities for chosen viewers (ADR i0544).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

const GLOWING: i8 = 0x40;
const SNEAKING: i8 = 0x02;

async fn others(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_millis(600)).await.unwrap()
}

/// What `client` is told in a while: of entities, and of teams.
async fn told(client: &mut TestClient) -> (Vec<Other>, Vec<Seen>) {
    let got = others(client).await;
    let teams = got.iter().filter_map(|o| match o {
        Other::Teamed(team) => Some((**team).clone()),
        _ => None,
    });
    let teams = teams.collect();
    (got, teams)
}

/// The shared flags that `id` was last given.
fn flags(got: &[Other], id: i32) -> Option<i8> {
    got.iter().rev().find_map(|o| match o {
        Other::Posed { id: of, flags, .. } if *of == id => Some(*flags),
        Other::Described { id: of, values } if *of == id => {
            values.iter().find_map(|(i, v)| match v {
                EntityDataValue::Byte { value } if *i == 0 => Some(*value),
                _ => None,
            })
        }
        _ => None,
    })
}

fn spawned_at(got: &[Other], x: f64) -> Option<(i32, String)> {
    got.iter().rev().find_map(|o| match o {
        Other::Spawned {
            id, uuid, position, ..
        } if position.0.to_bits() == x.to_bits() => Some((*id, uuid.to_string())),
        _ => None,
    })
}

#[tokio::test]
async fn one_viewer_gets_the_outline_and_colour_and_the_team_is_kept() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:hide", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        let (mut carl, _) = join(&instance, "Carl").await;
        let b = offline_uuid("Bob");
        let got = others(&mut ann).await;
        let bob_id = got.iter().find_map(|o| match o {
            Other::Spawned { id, uuid, .. } if *uuid == b => Some(*id),
            _ => None,
        });
        let bob_id = bob_id.unwrap();
        ann.command("vis team Bob").await.unwrap();
        told(&mut ann).await;
        told(&mut carl).await;

        ann.command("vis glow Bob red").await.unwrap();
        let (got, teams) = told(&mut ann).await;
        assert_eq!(flags(&got, bob_id), Some(GLOWING), "{scope}: {got:?}");
        let glow = teams.iter().find_map(|s| match s {
            Seen::Team {
                name,
                prefix,
                color,
                members,
                ..
            } if members == &["Bob"] => Some((name.clone(), prefix.clone(), color.clone())),
            _ => None,
        });
        let (glow, prefix, color) = glow.unwrap_or_else(|| panic!("{scope}: {teams:?}"));
        assert_eq!(prefix, "[Blue] ", "{scope}");
        assert_eq!(color.as_deref(), Some("Red"), "{scope}");
        let (got, teams) = told(&mut carl).await;
        assert_eq!(flags(&got, bob_id), None, "{scope}: {got:?}");
        assert!(teams.is_empty(), "{scope}: {teams:?}");

        // Bob's own flags stay under the outline.
        bob.sneak(true).await.unwrap();
        let got = others(&mut ann).await;
        assert_eq!(flags(&got, bob_id), Some(GLOWING | SNEAKING), "{scope}");

        ann.command("vis unglow Bob").await.unwrap();
        let (got, teams) = told(&mut ann).await;
        assert_eq!(flags(&got, bob_id), Some(SNEAKING), "{scope}: {got:?}");
        assert!(
            teams.contains(&Seen::TeamRemoved(glow.clone())),
            "{scope}: {teams:?}"
        );
        let back = teams.iter().any(|s| {
            matches!(s, Seen::TeamJoined(name, members) if name.ends_with("_blue") && members == &["Bob"])
        });
        assert!(back, "{scope}: {teams:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn npcs_and_entities_are_outlined_also_for_those_who_join_later() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:hide", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        others(&mut ann).await;
        ann.command("vis spawn").await.unwrap();
        let got = others(&mut ann).await;
        let [(npc, _), (stand, stand_uuid)] = [2.5, -1.5].map(|x| spawned_at(&got, x).unwrap());

        ann.command("vis glow-things gold").await.unwrap();
        let (got, teams) = told(&mut ann).await;
        for id in [npc, stand] {
            assert_eq!(flags(&got, id), Some(GLOWING), "{scope}: {got:?}");
        }
        let gold = |who: &str, teams: &[Seen]| {
            teams.iter().any(|s| {
                matches!(s, Seen::Team { color, members, .. }
                    if color.as_deref() == Some("Gold") && members == &[who])
            })
        };
        for who in ["Guide", stand_uuid.as_str()] {
            assert!(gold(who, &teams), "{scope}: {who}: {teams:?}");
        }

        let (mut bob, _) = join(&instance, "Bob").await;
        let (got, teams) = told(&mut bob).await;
        for (x, who) in [(2.5, "Guide"), (-1.5, stand_uuid.as_str())] {
            let (id, _) = spawned_at(&got, x).unwrap();
            assert_eq!(flags(&got, id), Some(GLOWING), "{scope}: {got:?}");
            assert!(gold(who, &teams), "{scope}: {who}: {teams:?}");
        }

        ann.command("vis unglow-things").await.unwrap();
        let (got, teams) = told(&mut ann).await;
        for id in [npc, stand] {
            assert_eq!(flags(&got, id), Some(0), "{scope}: {got:?}");
        }
        let removed = teams.iter().filter(|s| matches!(s, Seen::TeamRemoved(_)));
        assert_eq!(removed.count(), 2, "{scope}: {teams:?}");
        instance.shutdown().await;
    }
}
