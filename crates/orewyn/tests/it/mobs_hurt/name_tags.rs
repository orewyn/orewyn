//! A renamed name tag names a mob: clients see the name, the tag is used up, the mob stays
//! and keeps its name over a restart, and the death message of a player that it kills says it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, InteractionHand};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, start};

use super::{config, next, spawned};

/// Gives Ann, in survival, one name tag that was renamed `name`.
async fn tag(instance: &Instance, ann: &mut TestClient, name: &str) {
    instance.command("gamemode creative Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    let value = TextComponent::from_nbt(Nbt::String(name.into())).unwrap();
    let named = vec![DataComponent::CustomName { value }];
    ann.set_creative_stack(HOTBAR, item("name_tag"), 1, named)
        .await
        .unwrap();
    // The command must not overtake the packet.
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("gamemode survival Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
}

/// Whether the client was told that the entity is called `name`.
fn called(seen: &[Other], entity: i32, name: &str) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { id, values } if *id == entity => values.iter().any(|(index, value)| {
            *index == 2
                && matches!(value, EntityDataValue::OptionalComponent { value: Some(text) }
                    if format!("{text:?}").contains(name))
        }),
        _ => false,
    })
}

async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str, at: &str) -> i32 {
    instance.command(&format!("summon {kind} {at}"));
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    spawned(&seen, kind)[0]
}

/// Brings the one mob of `kind` back beside Ann, as it may have wandered out of reach.
async fn fetch(instance: &Instance, ann: &mut TestClient, kind: &str) {
    instance.command(&format!("tp @e[type={kind},limit=1] 1.5 63 0.5"));
    ann.others_for(Duration::from_millis(200)).await.unwrap();
}

async fn hand(ann: &mut TestClient, entity: i32) {
    ann.use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_named_cow_shows_its_name_uses_the_tag_up_and_keeps_it_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let cow = summon(&instance, &mut ann, "cow", "1.5 63 0.5").await;
    let pig = summon(&instance, &mut ann, "pig", "0.5 63 1.5").await;
    tag(&instance, &mut ann, "Bessie").await;

    fetch(&instance, &mut ann, "cow").await;
    hand(&mut ann, cow).await;
    next(&mut ann, |s| called(s, cow, "Bessie")).await;
    // The one tag is gone.
    fetch(&instance, &mut ann, "pig").await;
    hand(&mut ann, pig).await;
    let later = ann.others_for(Duration::from_secs(1)).await.unwrap();
    assert!(!called(&later, pig, "Bessie"), "{later:#?}");
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Away and back, so that the cow is told of again.
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_for(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
    next(&mut ann, |s| {
        spawned(s, "cow")
            .iter()
            .any(|&cow| called(s, cow, "Bessie"))
    })
    .await;
    instance.shutdown().await;
}

/// A zombie of a spawn egg in a dispenser at `x`, which despawns as one of the spawn cycle
/// does; `summon`ed mobs never do.
async fn hatch(instance: &Instance, ann: &mut TestClient, x: i32) -> i32 {
    instance.command(&format!(
        "setblock {x} 63 3 dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:zombie_spawn_egg\",count:1}}]}}"
    ));
    instance.command(&format!("setblock {x} 63 4 redstone_block"));
    let seen = next(ann, |s| !spawned(s, "zombie").is_empty()).await;
    spawned(&seen, "zombie")[0]
}

#[tokio::test]
async fn a_named_monster_never_despawns() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Zombies burn by day, and only those of the eggs are wanted.
    instance.command("time set night");
    instance.command("gamerule spawn_mobs false");
    let named = hatch(&instance, &mut ann, 1).await;
    // Creative mode, which zombies leave alone, keeps the tag.
    tag(&instance, &mut ann, "Bob").await;
    instance.command("gamemode creative Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    fetch(&instance, &mut ann, "zombie").await;
    hand(&mut ann, named).await;
    next(&mut ann, |s| called(s, named, "Bob")).await;
    let other = hatch(&instance, &mut ann, -1).await;

    // More than 128 blocks above them, where a monster leaves at once.
    instance.command("tp Ann 0.5 200 0.5");
    let gone = |s: &[Other], id| {
        s.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
    };
    let mut seen = next(&mut ann, |s| gone(s, other)).await;
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(!gone(&seen, named), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_death_message_names_the_named_wolf() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let wolf = summon(&instance, &mut ann, "wolf", "1.5 63 0.5").await;
    tag(&instance, &mut ann, "Rex").await;
    fetch(&instance, &mut ann, "wolf").await;
    hand(&mut ann, wolf).await;
    next(&mut ann, |s| called(s, wolf, "Rex")).await;

    fetch(&instance, &mut ann, "wolf").await;
    ann.attack(wolf).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(40);
    let died = Fought::Died("death.attack.mob(Ann,Rex)".to_owned());
    let mut seen = Vec::new();
    while !seen.contains(&died) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.fought_for(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sheared_mooshroom_leaves_a_cow_of_its_name() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mooshroom = summon(&instance, &mut ann, "mooshroom", "1.5 63 0.5").await;
    tag(&instance, &mut ann, "Toad").await;
    fetch(&instance, &mut ann, "mooshroom").await;
    hand(&mut ann, mooshroom).await;
    next(&mut ann, |s| called(s, mooshroom, "Toad")).await;

    instance.command("give Ann shears");
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    fetch(&instance, &mut ann, "mooshroom").await;
    hand(&mut ann, mooshroom).await;
    next(&mut ann, |s| {
        spawned(s, "cow").iter().any(|&cow| called(s, cow, "Toad"))
    })
    .await;
    instance.shutdown().await;
}
