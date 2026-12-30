//! Outlining players, NPCs and entities for chosen viewers (ADR-0383).

use crate::common;

use std::slice::from_ref;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, no_others_for, others_until};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

const GLOWING: i8 = 0x40;
const SNEAKING: i8 = 0x02;

fn teams(got: &[Other]) -> Vec<Seen> {
    let teams = got.iter().filter_map(|o| match o {
        Other::Teamed(team) => Some((**team).clone()),
        _ => None,
    });
    teams.collect()
}

/// What `client` is told of entities and of teams, until `done` holds for it.
async fn told(
    client: &mut TestClient,
    done: impl Fn(&[Other], &[Seen]) -> bool,
) -> (Vec<Other>, Vec<Seen>) {
    let got = others_until(client, |got| done(got, &teams(got))).await;
    let teams = teams(&got);
    assert!(done(&got, &teams), "{got:?}");
    (got, teams)
}

/// The team that has `who` alone: its name, prefix and colour.
fn team_of(teams: &[Seen], who: &str) -> Option<(String, String, Option<String>)> {
    teams.iter().find_map(|s| match s {
        Seen::Team {
            name,
            prefix,
            color,
            members,
            ..
        } if members == &[who] => Some((name.clone(), prefix.clone(), color.clone())),
        _ => None,
    })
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
    let instance = plugins::start(&only("test:hide"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut carl, _) = join(&instance, "Carl").await;
    let b = offline_uuid("Bob");
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, uuid, .. } if *uuid == b => Some(*id),
            _ => None,
        })
    };
    let (got, _) = told(&mut ann, |got, _| spawned(got).is_some()).await;
    let bob_id = spawned(&got).unwrap();
    told(&mut carl, |got, _| spawned(got).is_some()).await;
    ann.command("vis team Bob").await.unwrap();
    told(&mut ann, |_, teams| team_of(teams, "Bob").is_some()).await;

    ann.command("vis glow Bob red").await.unwrap();
    let glows = |got: &[Other], teams: &[Seen]| {
        flags(got, bob_id) == Some(GLOWING) && team_of(teams, "Bob").is_some()
    };
    let (got, teams) = told(&mut ann, glows).await;
    assert_eq!(flags(&got, bob_id), Some(GLOWING), "{got:?}");
    let (glow, prefix, color) = team_of(&teams, "Bob").unwrap_or_else(|| panic!("{teams:?}"));
    assert_eq!(prefix, "[Blue] ");
    assert_eq!(color.as_deref(), Some("Red"));
    let shown = |o: &Other| matches!(o, Other::Teamed(_)) || flags(from_ref(o), bob_id).is_some();
    no_others_for(&mut carl, 600, shown).await;

    // Bob's own flags stay under the outline.
    bob.sneak(true).await.unwrap();
    let both = Some(GLOWING | SNEAKING);
    let (got, _) = told(&mut ann, |got, _| flags(got, bob_id) == both).await;
    assert_eq!(flags(&got, bob_id), both);

    ann.command("vis unglow Bob").await.unwrap();
    let removed = Seen::TeamRemoved(glow);
    let back = |teams: &[Seen]| {
        teams.iter().any(|s| {
            matches!(s, Seen::TeamJoined(name, members) if name.ends_with("_blue") && members == &["Bob"])
        })
    };
    let unglowed = |got: &[Other], teams: &[Seen]| {
        flags(got, bob_id) == Some(SNEAKING) && teams.contains(&removed) && back(teams)
    };
    let (got, teams) = told(&mut ann, unglowed).await;
    assert_eq!(flags(&got, bob_id), Some(SNEAKING), "{got:?}");
    assert!(teams.contains(&removed), "{teams:?}");
    assert!(back(&teams), "{teams:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn npcs_and_entities_are_outlined_also_for_those_who_join_later() {
    let instance = plugins::start(&only("test:hide"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("vis spawn").await.unwrap();
    let both =
        |got: &[Other], _: &[Seen]| [2.5, -1.5].iter().all(|&x| spawned_at(got, x).is_some());
    let (got, _) = told(&mut ann, both).await;
    let [(npc, _), (stand, stand_uuid)] = [2.5, -1.5].map(|x| spawned_at(&got, x).unwrap());

    let gold = |who: &str, teams: &[Seen]| {
        teams.iter().any(|s| {
            matches!(s, Seen::Team { color, members, .. }
                    if color.as_deref() == Some("Gold") && members == &[who])
        })
    };
    let golden = |teams: &[Seen]| {
        ["Guide", stand_uuid.as_str()]
            .iter()
            .all(|who| gold(who, teams))
    };
    ann.command("vis glow-things gold").await.unwrap();
    let glowing = |got: &[Other], teams: &[Seen]| {
        [npc, stand]
            .iter()
            .all(|&id| flags(got, id) == Some(GLOWING))
            && golden(teams)
    };
    let (got, teams) = told(&mut ann, glowing).await;
    for id in [npc, stand] {
        assert_eq!(flags(&got, id), Some(GLOWING), "{got:?}");
    }
    assert!(golden(&teams), "{teams:?}");

    let (mut bob, _) = join(&instance, "Bob").await;
    let outlined = |got: &[Other], teams: &[Seen]| {
        [2.5, -1.5]
            .iter()
            .all(|&x| spawned_at(got, x).is_some_and(|(id, _)| flags(got, id) == Some(GLOWING)))
            && golden(teams)
    };
    let (got, teams) = told(&mut bob, outlined).await;
    for (x, who) in [(2.5, "Guide"), (-1.5, stand_uuid.as_str())] {
        let (id, _) = spawned_at(&got, x).unwrap();
        assert_eq!(flags(&got, id), Some(GLOWING), "{got:?}");
        assert!(gold(who, &teams), "{who}: {teams:?}");
    }

    ann.command("vis unglow-things").await.unwrap();
    let removals = |teams: &[Seen]| {
        let removed = teams.iter().filter(|s| matches!(s, Seen::TeamRemoved(_)));
        removed.count()
    };
    let unglowed = |got: &[Other], teams: &[Seen]| {
        [npc, stand].iter().all(|&id| flags(got, id) == Some(0)) && removals(teams) >= 2
    };
    let (got, teams) = told(&mut ann, unglowed).await;
    for id in [npc, stand] {
        assert_eq!(flags(&got, id), Some(0), "{got:?}");
    }
    assert_eq!(removals(&teams), 2, "{teams:?}");
    let removal = |o: &Other| matches!(o, Other::Teamed(t) if matches!(**t, Seen::TeamRemoved(_)));
    no_others_for(&mut ann, 600, removal).await;
    instance.shutdown().await;
}
