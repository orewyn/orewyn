//! One plugin runs many mobs: the admin's limit, one call that reads them all, and spawn
//! rules with conditions, several for a type, on biomes and structures (ADR-0559).

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::spawning::structures::Built;
use common::building::{joined, providers, registry_id, with_mobs, world};
use common::flat::flat;
use common::plugins;
use common::worlds::join;

/// An instance with `test:horde` on a flat stone floor with physics, and the folder of
/// its package, which the instance watches.
async fn start(providers: WorldProviders, extra: &str) -> (Instance, plugins::Dir) {
    // The outposts of `test:stock` have a list of their own.
    let packages = plugins::packages_of(&["orewyn_test_horde", "orewyn_test_stock"]);
    let dir = scene::add(packages).file("test:stock", "config.toml", "outposts = true\n");
    let world = with_mobs(&world("creative", 0.5, None))
        // Mobs appear more than 24 blocks away, so the client looks farther.
        .replace("view-distance = 2", "view-distance = 5");
    let config = plugins::config(&dir, &format!("{world}\n{extra}"));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    (instance, dir)
}

/// The next message that starts with `prefix`.
async fn said(client: &mut TestClient, prefix: &str) -> String {
    loop {
        match client.next_seen(Duration::from_secs(20)).await.unwrap() {
            Some(Seen::Message(m)) if m.starts_with(prefix) => return m,
            Some(_) => {}
            None => panic!("no `{prefix}` message"),
        }
    }
}

/// Spawns `count` zombies, and gives what the plugin said and what it then reads.
async fn horde(limit: u32, count: u32) -> (String, String, usize) {
    let extra = format!("[plugin-limits]\nentities = {limit}\n");
    let (instance, _dir) = start(providers("stone"), &extra).await;
    scene::gamerule(&instance, "spawn_mobs", false);
    let mut ann = joined(&instance, "Ann").await;
    ann.command(&format!("horde spawn {count}")).await.unwrap();
    let spawned = said(&mut ann, "spawned ").await;
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    ann.command("horde read").await.unwrap();
    let read = said(&mut ann, "read ").await;
    // One who joins now is told of every mob that is there.
    let mut bob = joined(&instance, "Bob").await;
    let zombie = registry_id("entity_type", "zombie");
    let mut seen = 0;
    for _ in 0..20 {
        bob.others_in(Duration::from_millis(500)).await.unwrap();
        seen = bob.entities().filter(|e| e.kind == zombie).count();
        if seen >= count.min(limit) as usize {
            break;
        }
    }
    instance.shutdown().await;
    (spawned, read, seen)
}

#[tokio::test]
async fn a_plugin_has_as_many_entities_as_the_admin_allows() {
    let (spawned, read, seen) = horde(3, 5).await;
    assert_eq!(spawned, "spawned 3: a plugin has at most 3 entities");
    assert!(read.starts_with("read 3 3 "), "{read}");
    assert_eq!(seen, 3);
}

#[tokio::test]
async fn one_call_reads_more_than_1024_mobs_with_their_health_and_components() {
    let (spawned, read, seen) = horde(2000, 1100).await;
    assert_eq!(spawned, "spawned 1100: ok");
    assert!(read.starts_with("read 1100 1100 "), "{read}");
    assert!(read.contains("(0, [-9.75, 63.0, 2.5], ["), "{read}");
    assert!(
        read.contains("(\"test:horde-mark\", [1, 2, 3, 4])"),
        "{read}"
    );
    assert_eq!(seen, 1100, "{read}");
}

/// The types of the entities that appear by themselves at midnight, with `structure` over
/// the flat world, until all of `wanted` did and a while longer.
async fn natural(structure: Option<&'static str>, wanted: &[i32]) -> BTreeSet<i32> {
    let providers = structure.map_or_else(
        || providers("stone"),
        |id| {
            let built = Arc::new(Built {
                flat: flat(),
                id,
                start: 0,
            });
            WorldProviders::default().generator("test:flat", built)
        },
    );
    let (instance, _dir) = start(providers, "").await;
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, 18000);
    // Not `joined`: its wait for chunks drops the mobs that spawn meanwhile.
    let (mut ann, _) = join(&instance, "Ann").await;
    let mut kinds = BTreeSet::new();
    let mut after = 0;
    for _ in 0..60 {
        for seen in ann.others_in(Duration::from_millis(500)).await.unwrap() {
            if let Other::Spawned { kind, .. } = seen {
                kinds.insert(kind);
            }
        }
        if wanted.iter().all(|k| kinds.contains(k)) {
            after += 1;
        }
        if after == 6 {
            break;
        }
    }
    instance.shutdown().await;
    kinds
}

/// Whether a mob of the type `kind` appears within `ticks` half seconds.
async fn appears(client: &mut TestClient, kind: i32, ticks: u32) -> bool {
    for _ in 0..ticks {
        let seen = client.others_in(Duration::from_millis(500)).await.unwrap();
        let spawned = |o: &Other| matches!(o, Other::Spawned { kind: k, .. } if *k == kind);
        if seen.iter().any(spawned) {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn the_spawn_rules_of_a_plugin_stop_when_it_is_turned_off_after_traps() {
    common::logs::capture();
    let limits = "[plugin-limits]\ntraps-before-pause = 1\n";
    let (instance, dir) = start(providers("stone"), limits).await;
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, 18000);
    // Vanilla's cycle never spawns villagers.
    let [villager] = kinds(["villager"]);
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(appears(&mut ann, villager, 60).await);
    ann.command("horde trap").await.unwrap();
    let stats = instance.kernel_stats();
    while stats.pauses().is_empty() {
        ann.others_in(Duration::from_millis(100)).await.unwrap();
    }
    assert_eq!(stats.pauses()[0].0, "test:horde");
    // Only the admin turns a plugin off: its package goes.
    for entry in std::fs::read_dir(&dir.path).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().contains("orewyn_test_horde") {
            std::fs::remove_file(path).unwrap();
        }
    }
    while !common::logs::has_line(&["plugin removed by a reload", "test:horde"]) {
        ann.others_in(Duration::from_millis(100)).await.unwrap();
    }
    // What was on its way to the client arrives first.
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    assert!(!appears(&mut ann, villager, 10).await);
    instance.shutdown().await;
}

fn kinds<const N: usize>(names: [&str; N]) -> [i32; N] {
    names.map(|name| registry_id("entity_type", name))
}

#[tokio::test]
async fn rules_of_any_type_spawn_where_all_their_conditions_hold() {
    // Vanilla's cycle never spawns villagers or armour stands.
    let wanted = kinds(["villager", "armor_stand"]);
    let seen = natural(None, &wanted).await;
    for kind in wanted {
        assert!(seen.contains(&kind), "{kind} in {seen:?}");
    }
    for kind in kinds(["snow_golem", "iron_golem", "copper_golem"]) {
        assert!(!seen.contains(&kind), "{kind} in {seen:?}");
    }
}

#[tokio::test]
async fn a_rule_joins_the_spawn_list_of_a_structure() {
    // An outpost has its own list of monsters, which replaces the biome's and its rules.
    let [pillager, copper] = kinds(["pillager", "copper_golem"]);
    let outpost = natural(Some("minecraft:pillager_outpost"), &[copper]).await;
    assert!(outpost.contains(&copper), "{outpost:?}");
    let listed = BTreeSet::from([pillager, copper]);
    assert!(outpost.is_subset(&listed), "{outpost:?}");
    // An igloo has none: its rules add to the biome's.
    let wanted = kinds(["iron_golem", "villager"]);
    let igloo = natural(Some("minecraft:igloo"), &wanted).await;
    for kind in wanted {
        assert!(igloo.contains(&kind), "{kind} in {igloo:?}");
    }
    assert!(!igloo.contains(&copper), "{igloo:?}");
}
