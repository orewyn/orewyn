//! `host:npcs` with an NPC that is another kind of entity (ADR i0543).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, entity_kind, join, others_until, seen};
use orewyn::protocol::generated::types::{EntityDataValue, Pose};
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The last entity that the client was shown where the NPC stands, with its type.
fn npc(seen: &[Other]) -> Option<(i32, i32)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Spawned {
            id, kind, position, ..
        } if position.0.to_bits() == 2.5_f64.to_bits() => Some((*id, *kind)),
        _ => None,
    })
}

/// The value that the client was last told for `index` of entity `npc`.
fn value(seen: &[Other], npc: i32, index: u8) -> Option<EntityDataValue> {
    seen.iter()
        .rev()
        .filter_map(|o| match o {
            Other::Described { id, values } if *id == npc => Some(values),
            _ => None,
        })
        .flatten()
        .find(|(i, _)| *i == index)
        .map(|(_, v)| v.clone())
}

fn scaled(seen: &[Other], npc: i32) -> Option<f64> {
    seen.iter().find_map(|o| match o {
        Other::Attributed { id, values } if *id == npc => values.first().map(|&(_, v)| v),
        _ => None,
    })
}

/// Waits until the NPC is of this kind and `done` holds, and gives its ID.
async fn becomes(
    client: &mut TestClient,
    kind: &str,
    done: impl Fn(&[Other], i32) -> bool,
) -> (i32, Vec<Other>) {
    let kind = entity_kind(kind);
    let held = |s: &[Other]| npc(s).is_some_and(|(id, k)| k == kind && done(s, id));
    let seen = others_until(client, held).await;
    let Some((id, got)) = npc(&seen) else {
        panic!("no NPC: {seen:?}");
    };
    assert!(got == kind && done(&seen, id), "{seen:?}");
    (id, seen)
}

#[tokio::test]
async fn an_npc_becomes_another_entity_with_its_look_and_stays_so() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:npc-acts", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        becomes(&mut ann, "player", |_, _| true).await;

        ann.command("act lamb").await.unwrap();
        let (id, told) = becomes(&mut ann, "sheep", |s, id| scaled(s, id).is_some()).await;
        assert_eq!(scaled(&told, id), Some(2.0), "{scope}");
        assert!(
            matches!(
                value(&told, id, 16),
                Some(EntityDataValue::Boolean { value: true })
            ),
            "{scope}: a baby: {told:?}"
        );
        assert!(
            matches!(
                value(&told, id, 18),
                Some(EntityDataValue::Byte { value: 6 })
            ),
            "{scope}: pink wool: {told:?}"
        );
        assert!(
            matches!(
                value(&told, id, 3),
                Some(EntityDataValue::Boolean { value: true })
            ),
            "{scope}: its name shows: {told:?}"
        );

        // It does not walk or fall, and a hit neither hurts nor removes it.
        ann.attack(id).await.unwrap();
        let after = ann.others_for(Duration::from_millis(500)).await.unwrap();
        let stirred = after.iter().any(|o| {
            matches!(o, Other::Moved { id: of, .. } | Other::Damaged(of) if *of == id)
                || matches!(o, Other::Spawned { .. })
        });
        assert!(!stirred, "{scope}: {after:?}");

        ann.command("act again").await.unwrap();
        let sneaks = |s: &[Other]| {
            matches!(
                value(s, id, 6),
                Some(EntityDataValue::Pose {
                    value: Pose::Crouching
                })
            )
        };
        let told = others_until(&mut ann, sneaks).await;
        assert!(sneaks(&told) && npc(&told).is_none(), "{scope}: {told:?}");

        // One who comes later sees the same look.
        let (mut bob, _) = join(&instance, "Bob").await;
        let (at_bob, told) = becomes(&mut bob, "sheep", |s, id| value(s, id, 18).is_some()).await;
        assert!(
            matches!(
                value(&told, at_bob, 18),
                Some(EntityDataValue::Byte { value: 6 })
            ),
            "{scope}: {told:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_villager_has_its_profession_and_pose_and_a_cow_its_variant() {
    let instance = plugins::start(&only("test:npc-acts", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    becomes(&mut ann, "player", |_, _| true).await;

    ann.command("act smith").await.unwrap();
    let (id, told) = becomes(&mut ann, "villager", |s, id| value(s, id, 19).is_some()).await;
    let Some(EntityDataValue::VillagerData { value: data }) = value(&told, id, 19) else {
        panic!("{told:?}");
    };
    // Plains, toolsmith, level 5.
    assert_eq!(
        (data.villager_type.0, data.profession.0, data.level.0),
        (2, 13, 5)
    );
    assert!(
        matches!(
            value(&told, id, 6),
            Some(EntityDataValue::Pose {
                value: Pose::Sleeping
            })
        ),
        "{told:?}"
    );

    ann.command("act calf").await.unwrap();
    let (id, told) = becomes(&mut ann, "cow", |s, id| value(s, id, 18).is_some()).await;
    // Cold, temperate and warm, in the order of the registry.
    assert!(
        matches!(value(&told, id, 18), Some(EntityDataValue::CowVariant { value }) if value.0 == 2),
        "{told:?}"
    );

    ann.command("act apple").await.unwrap();
    let (id, told) = becomes(&mut ann, "item", |s, id| value(s, id, 8).is_some()).await;
    assert!(
        matches!(value(&told, id, 8), Some(EntityDataValue::ItemStack { .. })),
        "{told:?}"
    );

    // A text display takes its own scale, and no arm of it swings.
    ann.command("act sign").await.unwrap();
    let (id, _) = becomes(&mut ann, "text_display", |s, id| value(s, id, 12).is_some()).await;
    ann.command("act play").await.unwrap();
    let after = ann.others_for(Duration::from_millis(500)).await.unwrap();
    assert!(
        !after
            .iter()
            .any(|o| matches!(o, Other::Swung { id: of, .. } if *of == id)),
        "{after:?}"
    );

    // A painting faces a side: a client refuses one that faces down.
    ann.command("act art").await.unwrap();
    let painting = entity_kind("painting");
    let hung = |s: &[Other]| {
        s.iter()
            .any(|o| matches!(o, Other::Spawned { kind, data: 3, .. } if *kind == painting))
    };
    let told = others_until(&mut ann, hung).await;
    assert!(hung(&told), "{told:?}");

    ann.command("act giant").await.unwrap();
    let (id, told) = becomes(&mut ann, "player", |s, id| scaled(s, id).is_some()).await;
    assert_eq!(scaled(&told, id), Some(3.0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_look_that_the_kind_does_not_have_is_refused_by_name() {
    let instance = plugins::start(&only("test:npc-acts", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    becomes(&mut ann, "player", |_, _| true).await;
    seen(&mut ann, 200).await;
    ann.command("act wrong").await.unwrap();
    let got = seen(&mut ann, 1000).await;
    let said = |part: &str| {
        got.iter()
            .any(|s| matches!(s, Seen::Message(m) if m.contains(part)))
    };
    for part in [
        "a `cow` has no `color`",
        "a `creeper` has no `baby`",
        "`color` of a `sheep`",
        "a `player` has no `baby`",
        "`unicorn` is not an entity type",
    ] {
        assert!(said(part), "{part}: {got:?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_names_the_kind_that_the_npc_is() {
    let instance = plugins::start(&only("test:npc-acts", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    becomes(&mut ann, "player", |_, _| true).await;
    ann.command("act lamb").await.unwrap();
    let (id, _) = becomes(&mut ann, "sheep", |_, _| true).await;
    seen(&mut ann, 200).await;
    ann.attack(id).await.unwrap();
    let got = seen(&mut ann, 1000).await;
    assert!(
        got.contains(&Seen::Message("hit sheep 1".to_owned())),
        "{got:?}"
    );
    instance.shutdown().await;
}
