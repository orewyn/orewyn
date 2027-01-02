//! Weather: a player sees the rain and thunder that a command sets, snow and ice form where it is cold,
//! rain puts fire out, and the weather survives a restart (milestone 0.5.2).

mod claim;

use crate::common;
use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::common::scene;

use common::building::{joined, start, state, state_of, world};
use common::holds::until_holds;
use common::logs;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, respawn, seen, seen_until, stays};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::{Seen, TestClient};
use std::time::Duration;

#[tokio::test]
async fn players_see_rain_and_thunder_and_a_restart_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    stays(&mut ann, 400, |c| !c.sky().raining).await;

    let from = logs::lines().len();
    // The levels take five seconds of ticks to rise.
    instance.command("weather thunder 1000s");
    let storms = |c: &TestClient| {
        let sky = c.sky();
        sky.raining && sky.rain > 0.9 && sky.thunder > 0.9
    };
    until_holds(&mut ann, storms).await;
    assert!(logs::has_line_since(
        from,
        &["Set the weather to rain & thunder"]
    ));
    let sky = ann.sky();
    assert!(
        sky.raining && sky.rain > 0.9 && sky.thunder > 0.9,
        "{sky:?}"
    );

    // One who joins in a storm sees it at once.
    let mut bob = joined(&instance, "Bob").await;
    until_holds(&mut bob, |c| c.sky().raining && c.sky().rain > 0.9).await;
    assert!(bob.sky().raining && bob.sky().rain > 0.9);

    drop((ann, bob));
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path())
        .read_weather()
        .unwrap()
        .unwrap();
    assert!(saved.raining && saved.thundering && saved.rain_time > 0);

    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    until_holds(&mut ann, |c| c.sky().raining).await;
    assert!(ann.sky().raining, "{:?}", ann.sky());
    instance.command("weather clear");
    until_holds(&mut ann, |c| !c.sky().raining && c.sky().rain < 0.1).await;
    let sky = ann.sky();
    assert!(!sky.raining && sky.rain < 0.1, "{sky:?}");
    instance.shutdown().await;
}

/// The move builds a new level on the client, which starts with a clear sky.
#[tokio::test]
async fn one_who_moves_to_a_world_where_it_rains_is_told_of_the_rain() {
    let mover = plugins::world("test:world-mover-arena", "");
    let dir = plugins::stage(&[("orewyn_test_worlds", &[mover])]);
    // Only a world with a generator has a sky for weather. It is flat and narrow,
    // as a login waits while the kernel makes the arena's chunks.
    let flat_arena = "[worlds.\"orewyn:arena\"]\ngenerator = \"orewyn:flat\"\n\
         lighting = \"vanilla:lighting\"\npreset = \"flat\"\nbiome = \"minecraft:plains\"\n\
         flat = { layers = [\"3*minecraft:stone\"] }\n";
    let config = TWO_WORLDS
        .replace("[worlds.\"orewyn:arena\"]\n", flat_arena)
        .replace("[worlds]\n", "[worlds]\nview-distance = 2\n");
    let instance = plugins::start(&dir, &config).await;
    // Ann is moved to the arena, and the rain starts where Ann is.
    let (mut ann, _) = join(&instance, "Ann").await;
    let arena = respawn("orewyn:arena", (0.5, 100.0, 0.5));
    seen_until(&mut ann, |_, got| got.contains(&arena)).await;
    instance.command("execute at Ann run weather rain 1000s");
    // The client counts the rain once its level passes 0.2.
    let deadline = clock::now() + Duration::from_secs(90);
    while ann.sky().rain <= 0.3 {
        assert!(clock::now() < deadline, "{:?}", ann.sky());
        seen(&mut ann, 200).await;
    }

    let (mut bob, _) = join(&instance, "Bob").await;
    let got = seen_until(&mut bob, |_, got| {
        let at = got.iter().position(|s| *s == arena);
        at.is_some_and(|at| got.len() > at + 1)
    })
    .await;
    let at = got.iter().position(|s| *s == arena).unwrap();
    assert_eq!(got.get(at + 1), Some(&Seen::Weather(1, 0.0)), "{got:?}");
    instance.shutdown().await;
}

/// A flat world of one biome whose first free blocks are at y = -60.
pub(crate) async fn flat(biome: &str) -> Instance {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let scene = scene::line();
    let text = format!(
        "{scene}bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"orewyn:flat\"\nlighting = \"vanilla:lighting\"\nspawn = [0.5, -60.0, 0.5]\n\
         preset = \"flat\"\nbiome = \"{biome}\"\n[worlds.\"orewyn:world\".flat]\n\
         layers = [\"minecraft:bedrock\", \"3*minecraft:stone\"]\n"
    );
    let config = Config::from_toml(&text).expect("test config");
    Instance::start(&config)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Waits until the client sees one of the states at each position.
async fn shows(client: &mut TestClient, want: &[([i32; 3], &[Option<u32>])]) {
    let deadline = clock::now() + Duration::from_secs(90);
    while want
        .iter()
        .any(|&([x, y, z], states)| !states.contains(&client.block_at(x, y, z)))
    {
        let got: Vec<_> = want
            .iter()
            .map(|&([x, y, z], _)| client.block_at(x, y, z))
            .collect();
        assert!(clock::now() < deadline, "{got:?}, not {want:?}");
        seen(client, 200).await;
    }
}

#[tokio::test]
async fn cold_water_freezes_and_snow_falls_while_it_snows() {
    let instance = flat("minecraft:snowy_plains").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamerule random_tick_speed 1000");
    instance.command("setblock 2 -61 2 water");
    // It freezes without any snowfall, and no snow lies yet.
    shows(&mut ann, &[([2, -61, 2], &[state("ice")])]).await;
    assert_eq!(ann.block_at(4, -60, 4), state("air"));

    instance.command("weather rain 1000s");
    shows(&mut ann, &[([4, -60, 4], &[state("snow")])]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn rain_fills_cauldrons_and_wets_farmland() {
    let instance = flat("minecraft:plains").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamerule random_tick_speed 1000");
    // Many cauldrons, so that one of them is soon picked.
    instance.command("fill 0 -60 0 15 -60 7 cauldron");
    instance.command("weather rain 1000s");
    // Dry farmland turns to dirt at once, so the rain has to be falling first.
    seen(&mut ann, 3000).await;
    instance.command("setblock 4 -61 12 farmland");
    shows(
        &mut ann,
        &[([4, -61, 12], &[state_of("farmland[moisture=7]")])],
    )
    .await;
    let filled = [1, 2, 3].map(|l| state_of(&format!("water_cauldron[level={l}]")));
    let deadline = clock::now() + Duration::from_secs(90);
    while !(0..16).any(|x| (0..8).any(|z| filled.contains(&ann.block_at(x, -60, z)))) {
        assert!(clock::now() < deadline, "no cauldron filled");
        seen(&mut ann, 200).await;
    }
    // Rain is not snow, and warm ground stays bare.
    assert_eq!(ann.block_at(6, -60, 12), state("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn snow_grows_as_high_as_the_rule_lets_it() {
    let instance = flat("minecraft:snowy_plains").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamerule random_tick_speed 1000");
    instance.command("gamerule max_snow_accumulation_height 3");
    instance.command("weather rain 1000s");
    let high = state_of("snow[layers=3]");
    shows(&mut ann, &[([4, -60, 4], &[high])]).await;
    // It snows on, and the column stays at the bound.
    stays(&mut ann, 3000, |c| c.block_at(4, -60, 4) == high).await;
    instance.shutdown().await;
}
