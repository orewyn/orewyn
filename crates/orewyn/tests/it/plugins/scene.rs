//! Every part of `common::scene` changes what a client sees (issue #3436).

use std::fmt::Write as _;
use std::time::Duration;

use crate::common;
use common::answers::seen_until;
use common::building::{joined, registry_id, state_of, world};
use common::packages::package_of;
use common::scene::{self, In};
use common::worlds::join;
use common::{clock, logs, reload};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

async fn started() -> (Instance, TestClient) {
    logs::capture();
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Reads until `held` is true of the client.
async fn shows(client: &mut TestClient, what: &str, held: impl Fn(&TestClient) -> bool) {
    let deadline = clock::now() + Duration::from_secs(30);
    while !held(client) {
        assert!(clock::now() < deadline, "{what}: {:#?}", logs::lines());
        client.seen_for(Duration::from_millis(100)).await.unwrap();
    }
}

/// Reads until an effect of the client starts or ends as `want` says.
async fn effected(client: &mut TestClient, want: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = String::new();
    while !seen.contains(want) {
        assert!(clock::now() < deadline, "{want}: {seen}");
        let more = client
            .effected_for(Duration::from_millis(100))
            .await
            .unwrap();
        write!(seen, "{more:?}").unwrap();
    }
}

fn block_is(client: &TestClient, [x, y, z]: [i32; 3], state: &str) -> bool {
    client.block_at(x, y, z) == state_of(state)
}

fn mob(client: &TestClient, kind: &str) -> Option<(f64, f64, f64)> {
    let kind = registry_id("entity_type", kind);
    client
        .entities()
        .find(|e| e.kind == kind)
        .map(|e| e.position)
}

#[tokio::test]
async fn a_scene_sets_blocks_with_properties_and_data() {
    let (instance, mut ann) = started().await;
    scene::block(&instance, [2, 63, 0], "chest[facing=east]{Items:[]}");
    scene::block(
        &instance,
        [3, 63, 0],
        "oak_sign[rotation=4]{front_text:{messages:['a','','','']}}",
    );
    scene::fill(&instance, [2, 63, 2], [4, 63, 2], "oak_log[axis=x]");
    shows(&mut ann, "the blocks", |c| {
        block_is(c, [2, 63, 0], "chest[facing=east]")
            && block_is(c, [3, 63, 0], "oak_sign[rotation=4]")
            && block_is(c, [2, 63, 2], "oak_log[axis=x]")
            && c.block_entity_at(3, 63, 0)
                .is_some_and(|(_, data)| format!("{data:?}").contains("front_text"))
    })
    .await;
    // `replace` reads the world as the last tick left it.
    scene::fill(&instance, [2, 63, 2], [3, 63, 2], "glass replace oak_log");
    shows(&mut ann, "the logs replaced", |c| {
        block_is(c, [2, 63, 2], "glass") && block_is(c, [4, 63, 2], "oak_log[axis=x]")
    })
    .await;
}

#[tokio::test]
async fn a_scene_sets_up_a_player() {
    let (instance, mut ann) = started().await;
    scene::give(
        &instance,
        "@a",
        "stick[custom_data={a:1},max_stack_size=16]",
        3,
    );
    let stick = registry_id("item", "stick");
    let holds = |s: &Seen| matches!(s, Seen::Screen(s) if s.window == 0 && s.at(36).is_some_and(|h| h.item == stick && h.count == 3));
    let got = seen_until(&mut ann, |got| got.iter().any(holds)).await;
    assert!(got.iter().any(holds), "{got:?}");
    scene::clear(&instance, "Ann");
    scene::gamemode(&instance, "Ann", "creative");
    scene::experience(&instance, "Ann", 3, true);
    scene::tell(&instance, "Ann", "ready");
    let done = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Screen(s) if s.window == 0 && s.at(36).is_none()))
            && got.contains(&Seen::GameMode(1))
            && got
                .iter()
                .any(|s| matches!(s, Seen::Experience { level: 3, .. }))
            && got
                .iter()
                .any(|s| matches!(s, Seen::Message(m) if m.contains("ready")))
    };
    let got = seen_until(&mut ann, done).await;
    assert!(done(&got), "{got:?}");
}

#[tokio::test]
async fn a_scene_places_and_changes_mobs() {
    let (instance, mut ann) = started().await;
    scene::summon(
        &instance,
        "pig",
        [2.5, 63.0, 2.5],
        "{NoAI:1b,Tags:['kept']}",
    );
    scene::summon(&instance, "minecraft:cow", [-2.5, 63.0, 2.5], "{NoAI:1b}");
    shows(&mut ann, "the mobs", |c| {
        mob(c, "pig") == Some((2.5, 63.0, 2.5)) && mob(c, "cow").is_some()
    })
    .await;
    scene::tag(&instance, "@e[type=cow]", "moved");
    scene::teleport(&instance, "@e[tag=kept]", [4.5, 63.0, 4.5]);
    shows(&mut ann, "the pig moved", |c| {
        mob(c, "pig") == Some((4.5, 63.0, 4.5))
    })
    .await;
    scene::meet(&instance, "@e[tag=moved]", "@e[tag=kept,limit=1]");
    shows(&mut ann, "the cow met it", |c| {
        mob(c, "cow") == Some((4.5, 63.0, 4.5))
    })
    .await;
    scene::item(&instance, [1, 62, 1], "stick");
    shows(&mut ann, "the item lies", |c| mob(c, "item").is_some()).await;
    scene::kill(&instance, "@e[type=pig]");
    shows(&mut ann, "the pig is gone", |c| mob(c, "pig").is_none()).await;

    scene::effect(&instance, "Ann", "speed", -1, 1);
    let speed = registry_id("mob_effect", "speed");
    let want = format!("effect: {speed}, amplifier: 1, duration: -1");
    effected(&mut ann, &want).await;
    scene::cure(&instance, "Ann", "speed");
    effected(&mut ann, "Ended").await;
}

#[tokio::test]
async fn a_scene_sets_the_world() {
    let (instance, mut ann) = started().await;
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, 13000);
    scene::difficulty(&instance, "hard");
    scene::border(&instance, [8.0, 8.0], 100.0);
    scene::weather(&instance, "thunder");
    let rains = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Weather(..)));
    let got = seen_until(&mut ann, rains).await;
    assert!(rains(&got), "{got:?}");
    shows(&mut ann, "time and border", |c| {
        c.time().is_some_and(|(_, day)| day == 13000)
            && c.border()
                .is_some_and(|b| format!("{b:?}").contains("100.0"))
    })
    .await;
}

#[tokio::test]
async fn a_scene_joins_the_plugins_of_a_test_and_other_worlds() {
    logs::capture();
    let dir = scene::add(package_of("orewyn_test_chunks"));
    let extra = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n\
         [worlds.\"orewyn:other\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";
    let running = reload::start_on(dir, extra, "stone").await;
    let other = In(&running.instance, "orewyn:other");
    scene::forceload(&other, [1600, 1600]);
    scene::forceload(&running.instance, [160, 160]);
    let (mut ann, _) = join(&running.instance, "Ann").await;
    scene::teleport(&other, "Ann", [0.5, 63.0, 0.5]);
    let moved = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Respawn { dimension, .. } if dimension == "orewyn:other"))
    };
    let got = seen_until(&mut ann, moved).await;
    assert!(moved(&got), "{got:?}");
    // A block in a chunk that is not loaded is left out.
    shows(&mut ann, "its chunk", |c| c.block_at(2, 63, 0).is_some()).await;
    scene::block(&other, [2, 63, 0], "gold_block");
    shows(&mut ann, "the other world", |c| {
        block_is(c, [2, 63, 0], "gold_block")
    })
    .await;
    // A forced chunk counts from the end of its tick.
    running.instance.command("forced");
    running.wait_for_log(&["heard 1 forced"]).await;
}

#[tokio::test]
async fn a_summon_into_a_chunk_that_is_not_loaded_makes_the_mob() {
    let (instance, mut ann) = started().await;
    // Far past what Ann loads.
    let at = [1000.5, 63.0, 0.5];
    scene::summon(&instance, "pig", at, "{NoAI:1b}");
    // The summon has run before Ann goes there.
    scene::tell(&instance, "Ann", "summoned");
    let told = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Message(m) if m.contains("summoned")))
    };
    let got = seen_until(&mut ann, told).await;
    assert!(told(&got), "{got:?}");
    scene::teleport(&instance, "Ann", at);
    shows(&mut ann, "the pig", |c| {
        mob(c, "pig") == Some((1000.5, 63.0, 0.5))
    })
    .await;
}
