//! `host:entities`: a plugin spawns an entity, reads it, marks it, moves it,
//! removes it and hears of it (ADR-0265).

use crate::common;
use crate::common::clock;
use crate::structure_blocks::{press, screen};

use std::time::Duration;

use common::building::{item, joined, place, seen_until_ack, start_plugins, world};
use common::mobs::dropped;
use common::holds::until_holds;
use common::lists::Lists;
use common::plugins::{self, Dir};
use common::worlds::{
    TWO_WORLDS, entity_kind, join, messages_until, no_others_for, others_until, seen_until,
};
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{StructureMode, StructureUpdateType};
use orewyn::tools::testclient::{Other, Seen, TestClient};

fn package() -> Dir {
    plugins::package_of("orewyn_test_entities")
}

#[tokio::test]
async fn a_plugin_spawns_reads_marks_moves_and_removes_an_entity() {
    let instance = plugins::start(&package(), TWO_WORLDS).await;
    let (mut watcher, _) = join(&instance, "Bob").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (said, seen) = tokio::join!(
        messages_until(&mut ann, "read nothing None", Duration::from_secs(5)),
        others_until(&mut watcher, |got| {
            got.iter().any(|o| matches!(o, Other::Removed(_)))
        })
    );
    for line in [
        "spawn ok",
        "attach ok",
        "`player` is not an entity type that a plugin can spawn",
        "entity 1 is in this world already",
        "no entity 9 in this world",
        "`test:other` is not a component that this plugin defines",
        "`test:mark` has 4 bytes, not 3",
        "orewyn:world/entity-spawned armor_stand test:entities 1 [2.5, 64.0, 0.5]",
        "the query has the entity",
        "read armor_stand [2.5, 64.0, 0.5] [90.0, 0.0] Some([1, 2, 3, 4])",
        "teleport ok",
        "detach ok",
        "read armor_stand [2.5, 64.0, 3.5] [180.0, 0.0] None",
        "remove ok",
        "orewyn:world/entity-removed armor_stand test:entities 1 [2.5, 64.0, 3.5]",
        "read nothing None",
    ] {
        assert!(said.iter().any(|m| m == line), "{line}: {said:?}");
    }

    let spawned = seen.iter().find_map(|o| match o {
        Other::Spawned { id, position, .. } if *position == (2.5, 64.0, 0.5) => Some(*id),
        _ => None,
    });
    let id = spawned.unwrap();
    assert!(
        seen.iter()
            .any(|o| matches!(o, Other::Moved { id: moved, position, .. }
                    if *moved == id && *position == (2.5, 64.0, 3.5))),
        "{seen:?}"
    );
    assert!(seen.contains(&Other::Removed(vec![id])), "{seen:?}");
    instance.shutdown().await;
}

/// The line that the plugin says about the entity that it kept.
async fn kept(client: &mut TestClient) -> String {
    client.command("stand kept").await.unwrap();
    loop {
        match client.next_seen(Duration::from_secs(5)).await.unwrap() {
            Some(Seen::Message(m)) if m.starts_with("kept ") => return m,
            Some(_) => {}
            None => panic!("the plugin did not answer"),
        }
    }
}

#[tokio::test]
async fn a_plugin_finds_its_entity_with_its_data_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = package();
    let start = || start_plugins(&plugins_dir, &extra);

    let instance = start().await;
    let mut ann = joined(&instance, "Ann").await;
    ann.command("stand keep").await.unwrap();
    messages_until(&mut ann, "kept", Duration::from_secs(5)).await;
    clock::ticks_pass(&instance, 2).await;
    let before = kept(&mut ann).await;
    assert_eq!(
        before,
        "kept Some((\"text_display\", [2.5, 64.0, 0.5], [90.0, 0.0])) Some([7, 0, 0, 7])"
    );
    instance.shutdown().await;

    let instance = start().await;
    let mut ann = joined(&instance, "Ann").await;
    assert_eq!(kept(&mut ann).await, before);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_structure_copies_an_entity_of_a_plugin_under_a_new_number() {
    let dir = tempfile::tempdir().unwrap();
    let lists = Lists::new("structure-plugin-entity");
    let extra = lists.toml() + &world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = package();
    let instance = start_plugins(&plugins_dir, &extra).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.command("stand keep").await.unwrap();
    messages_until(&mut ann, "kept", Duration::from_secs(5)).await;
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    seen_until_ack(&mut ann, 1).await;
    let text = entity_kind("text_display");
    until_holds(&mut ann, |c| c.entities().any(|e| e.kind == text)).await;
    let old: Vec<_> = ann.entities().map(|e| e.uuid).collect();

    // From [0, 63, 0] to [4, 66, 4], which holds the text at [2.5, 64, 0.5].
    let mut save = SetStructureBlock {
        offset_x: -1,
        offset_y: 0,
        offset_z: -2,
        ..screen(StructureMode::Save, "acme:text", [4, 3, 4])
    };
    save.flags.ignore_entities = false;
    press(&mut ann, StructureUpdateType::SaveArea, &save).await;
    let load = SetStructureBlock {
        mode: StructureMode::Load,
        offset_x: 10,
        ..save
    };
    press(&mut ann, StructureUpdateType::LoadArea, &load).await;
    until_holds(&mut ann, |c| c.entities().any(|e| !old.contains(&e.uuid))).await;
    let new: Vec<_> = ann
        .entities()
        .filter(|e| !old.contains(&e.uuid))
        .map(|e| (e.kind, e.position))
        .collect();
    assert_eq!(new, [(entity_kind("text_display"), (13.5, 64.0, 0.5))]);
    // The first keeps its number and what the plugin set on it.
    assert!(kept(&mut ann).await.contains("[2.5, 64.0, 0.5]"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_removed_plugin_takes_its_entities_along() {
    let dir = package();
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut watcher, _) = join(&instance, "Bob").await;
    let (_ann, _) = join(&instance, "Ann").await;
    let stand = |o: &Other| match o {
        Other::Spawned { id, position, .. } if *position == (2.5, 64.0, 0.5) => Some(*id),
        _ => None,
    };
    let seen = others_until(&mut watcher, |got| got.iter().any(|o| stand(o).is_some())).await;
    let id = seen.iter().find_map(stand).unwrap();
    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let gone = Other::Removed(vec![id]);
    let seen = others_until(&mut watcher, |got| got.contains(&gone)).await;
    assert!(seen.contains(&gone), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_a_trap_paused_keeps_its_entities_and_comes_back() {
    // A client that waits for the other must not be taken for gone.
    let limit = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-pause = 1\n").replace(
        "keep-alive-timeout-ms = 4000",
        "keep-alive-timeout-ms = 60000",
    );
    let instance = plugins::start(&package(), &limit).await;
    let (mut watcher, _) = join(&instance, "Bob").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The stand is there, and the plugin does not remove it on its own for a second.
    let stand =
        |o: &Other| matches!(o, Other::Spawned { position, .. } if *position == (2.5, 64.0, 0.5));
    others_until(&mut watcher, |got| got.iter().any(stand)).await;
    ann.command("stand boom").await.unwrap();
    let stats = instance.kernel_stats();
    // The pause of 1 second is over.
    let seen = others_until(&mut watcher, |_| {
        !stats.pauses().is_empty() && stats.paused_plugins().is_empty()
    })
    .await;
    let removed = |o: &Other| matches!(o, Other::Removed(_));
    assert!(!seen.iter().any(removed), "{seen:?}");
    no_others_for(&mut watcher, 500, removed).await;
    assert_eq!(stats.pauses()[0].0, "test:entities");
    assert!(stats.paused_plugins().is_empty());
    // The new copy answers: these worlds have none that the command names.
    ann.command("stand keep").await.unwrap();
    let answer = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("orewyn:world`"));
    let got = seen_until(&mut ann, |_, got| got.iter().any(answer)).await;
    assert!(got.iter().any(answer), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_runs_the_spawner_of_a_spawner_minecart_that_the_world_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = package();
    let start = || start_plugins(&plugins_dir, &extra);
    let cart = entity_kind("spawner_minecart");
    let seen = |got: &[Other], wanted: i32| {
        got.iter().find_map(|o| match o {
            Other::Spawned { kind, position, .. } if *kind == wanted => Some(*position),
            _ => None,
        })
    };

    let instance = start().await;
    instance.command("setblock 2 63 2 rail");
    let mut ann = joined(&instance, "Ann").await;
    ann.command("spawner-cart place").await.unwrap();
    others_until(&mut ann, |got| seen(got, cart).is_some()).await;
    ann.command("spawner-cart arm").await.unwrap();
    clock::ticks_pass(&instance, 2).await;
    instance.shutdown().await;

    let instance = start().await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| seen(got, cart).is_some()).await;
    let (x, _, z) = seen(&got, cart).unwrap();
    assert_eq!((x, z), (2.5, 2.5));
    ann.command("spawner-cart run").await.unwrap();
    let husk = entity_kind("husk");
    others_until(&mut ann, |got| seen(got, husk).is_some()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broken_spawner_minecart_leaves_a_plain_minecart() {
    let instance = start_plugins(&package(), &world("creative", 0.5, None)).await;
    instance.command("setblock 2 63 2 rail");
    let mut ann = joined(&instance, "Ann").await;
    ann.command("spawner-cart place").await.unwrap();
    let cart = entity_kind("spawner_minecart");
    others_until(&mut ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cart))
    })
    .await;
    instance.command("setblock 4 63 2 tnt");
    instance.command("setblock 4 63 3 redstone_block");
    let plain = item("minecart");
    others_until(&mut ann, |got| dropped(got).contains(&plain)).await;
    instance.shutdown().await;
}
