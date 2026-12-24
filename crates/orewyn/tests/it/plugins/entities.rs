//! `host:entities`: a plugin spawns an entity, reads it, marks it, moves it,
//! removes it and hears of it (ADR i0194).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::SCOPES;
use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::{Other, Seen, TestClient};

fn package(scope: &str) -> Dir {
    let dir = plugins::package_of("orewyn_test_entities");
    if scope.is_empty() {
        dir
    } else {
        dir.set("test:entities", scope)
    }
}

/// The messages up to and with `last`.
async fn until(client: &mut TestClient, last: &str) -> Vec<String> {
    let mut said = Vec::new();
    while said.last().is_none_or(|m| m != last) {
        match client.next_seen(Duration::from_secs(5)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => break,
        }
    }
    said
}

#[tokio::test]
async fn a_plugin_spawns_reads_marks_moves_and_removes_an_entity() {
    for scope in SCOPES {
        let instance = plugins::start(&package(scope), TWO_WORLDS).await;
        let (mut watcher, _) = join(&instance, "Bob").await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (said, seen) = tokio::join!(
            until(&mut ann, "read nothing None"),
            watcher.others_for(Duration::from_secs(3))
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
            assert!(said.iter().any(|m| m == line), "{scope}: {line}: {said:?}");
        }

        let seen = seen.unwrap();
        let spawned = seen.iter().find_map(|o| match o {
            Other::Spawned { id, position, .. } if *position == (2.5, 64.0, 0.5) => Some(*id),
            _ => None,
        });
        let id = spawned.unwrap();
        assert!(
            seen.iter()
                .any(|o| matches!(o, Other::Moved { id: moved, position, .. }
                    if *moved == id && *position == (2.5, 64.0, 3.5))),
            "{scope}: {seen:?}"
        );
        assert!(
            seen.contains(&Other::Removed(vec![id])),
            "{scope}: {seen:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_removed_plugin_takes_its_entities_along() {
    let dir = package(SCOPES[1]);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut watcher, _) = join(&instance, "Bob").await;
    let (_ann, _) = join(&instance, "Ann").await;
    let seen = watcher
        .others_for(Duration::from_millis(300))
        .await
        .unwrap();
    let id = seen
        .iter()
        .find_map(|o| match o {
            Other::Spawned { id, position, .. } if *position == (2.5, 64.0, 0.5) => Some(*id),
            _ => None,
        })
        .unwrap();
    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let seen = watcher.others_for(Duration::from_secs(4)).await.unwrap();
    assert!(seen.contains(&Other::Removed(vec![id])), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_asked_in_the_call_that_disables_the_plugin_does_not_stay() {
    let limit = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-disable = 1\n");
    let instance = plugins::start(&package(SCOPES[1]), &limit).await;
    let (mut watcher, _) = join(&instance, "Bob").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    watcher
        .others_for(Duration::from_millis(300))
        .await
        .unwrap();
    ann.command("stand boom").await.unwrap();
    let seen = watcher
        .others_for(Duration::from_millis(600))
        .await
        .unwrap();
    // The entity of before goes, so the plugin was turned off.
    assert!(
        seen.iter().any(|o| matches!(o, Other::Removed(_))),
        "{seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|o| matches!(o, Other::Spawned { position, .. } if *position == (2.5, 64.0, 6.5))),
        "{seen:?}"
    );
    instance.shutdown().await;
}
