//! A plugin turns the text of its command arguments into values.

use crate::common;
use crate::common::clock;
use crate::common::scene;
use orewyn::instance::Instance;

use common::building::item;
use common::inventory::{Player, some};
use common::lists::Lists;
use common::mobs::spawned;
use common::plugins;
use common::worlds::{join, others_until, seen_for_ticks};
use orewyn::tools::testclient::auth::offline_uuid;
use scene::Stage as _;
use std::time::Duration;

/// The answer to a command, and what else the instance says by the time it has handled it.
async fn run(ann: &mut Player, line: &str) -> Vec<String> {
    ann.client.command(line).await.unwrap();
    let mut told = ann.until_said(|_, said| !said.is_empty()).await;
    told.extend(ann.synced().await);
    told
}

/// An instance whose world has ground, which a plugin needs where it summons.
async fn on_ground(lists: &Lists) -> (Instance, plugins::Dir) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_command_values",
        "orewyn_test_flat",
    ]));
    let world = "[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n";
    let instance = plugins::start(&dir, &format!("{}{world}", lists.toml())).await;
    (instance, dir)
}

#[tokio::test]
async fn a_plugin_reads_components_items_predicates_and_particles() {
    // An operator is not kicked for spam: the spam count decays in real time, and these
    // commands come faster than that.
    let lists = Lists::new("values-read");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let dir = plugins::package_of("orewyn_test_command_values");
    let instance = plugins::start(&dir, &lists.toml()).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(300).await;

    let told = run(
        &mut ann,
        r#"shout {text:"Hi ",extra:[{text:"you",bold:true}]}"#,
    )
    .await;
    // The test client marks bold words with `*`.
    assert_eq!(told, ["Hi *you*"]);
    let told = run(&mut ann, r#"shout {selector:"@a"}"#).await;
    assert!(told[0].contains("not a text component"), "{told:?}");

    // `gift` answers nothing: wait for what it gives.
    let gift = "gift diamond_sword[damage=3,custom_name='My sword']";
    ann.client.command(gift).await.unwrap();
    let sword = item("diamond_sword");
    ann.until(|ann| ann.own.at(36).map(|s| (s.item, s.damage)) == Some((sword, 3)))
        .await;
    ann.client.command("gift stick").await.unwrap();
    ann.until(|ann| ann.own.at(37) == some("stick", 1)).await;

    assert_eq!(run(&mut ann, "zap *[damage=4]").await, ["zapped 0"]);
    assert_eq!(
        run(&mut ann, "zap diamond_sword[damage=3]").await,
        ["zapped 1"]
    );
    assert_eq!(ann.own.at(36), None);
    assert_eq!(ann.own.at(37), some("stick", 1));

    let told = run(&mut ann, "spark dust{color:[1.0,0.0,0.0],scale:2.0}").await;
    assert_eq!(told, ["dust Dust { color: Rgb(255, 0, 0), scale: 2.0 }"]);
    let told = run(&mut ann, r#"spark block{block_state:"stone"}"#).await;
    assert!(told[0].starts_with("block Block("), "{told:?}");

    // A stick's stack limit is a default component, and `enchantments` a sub-predicate of its own.
    let gift = "gift stick[enchantments={'minecraft:sharpness':2}]";
    ann.client.command(gift).await.unwrap();
    ann.until(|ann| ann.own.at(36) == some("stick", 1)).await;
    let zap = "zap stick[max_stack_size=64,enchantments~[{enchantments:'sharpness',levels:2}]]";
    assert_eq!(run(&mut ann, zap).await, ["zapped 1"]);
    let told = run(&mut ann, "zap stick[nope]").await;
    assert!(told[0].contains("Unknown item component"), "{told:?}");

    // Without its stack limit a stick does not stack, so it matches no limit.
    ann.client
        .command("gift stick[!max_stack_size]")
        .await
        .unwrap();
    ann.until(|ann| ann.own.at(36) == some("stick", 1)).await;
    assert_eq!(
        run(&mut ann, "zap stick[!max_stack_size]").await,
        ["zapped 1"]
    );

    let told = run(&mut ann, r#"spark item{item:"stick"}"#).await;
    assert!(told[0].starts_with("item Item("), "{told:?}");
    let vibration = "spark vibration{destination:{type:\"block\",pos:[1,70,2]},arrival_in_ticks:5}";
    let told = run(&mut ann, vibration).await;
    assert!(told[0].starts_with("vibration Vibration "), "{told:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_resolves_words_of_its_own_for_a_source_that_it_changed() {
    let lists = Lists::new("values-resolve");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let (instance, _dir) = on_ground(&lists).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    let (client, _) = join(&instance, "Bob").await;
    let mut bob = Player::new(client);
    ann.wait(300).await;
    bob.wait(300).await;
    // A plugin summons into loaded chunks only.
    ann.wait(1000).await;

    let line = "chain @e[type=cow,limit=1] ^ ^ ^2";
    assert_eq!(run(&mut ann, line).await, ["No entity was found"]);
    scene::summon(&instance, "cow", [0.0, 70.0, 0.0], "");
    others_until(&mut ann.client, |got| spawned(got, "cow") > 0).await;
    // Yaw 90 looks west, so two blocks ahead of the changed position are two less in x.
    let told = run(&mut ann, line).await;
    assert_eq!(told, [r#"7 ["minecraft:cow"] 8.5 70.0 10.5"#]);
    // A source of level 0 takes no selector, as a typed command does not.
    let told = run(&mut bob, line).await;
    assert!(told[0].contains("Selector not allowed"), "{told:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_where_entities_look_and_runs_lines_from_the_eyes() {
    let lists = Lists::new("values-place");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let (instance, _dir) = on_ground(&lists).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    // A plugin summons into loaded chunks only.
    ann.wait(1000).await;
    scene::summon(&instance, "cow", [0.0, 70.0, 0.0], "");
    others_until(&mut ann.client, |got| spawned(got, "cow") > 0).await;
    instance.arrange("teleport", "@e[type=cow] 0 70 0 45 10");
    seen_for_ticks(&instance, &mut ann.client, 2).await;

    let cow = "minecraft:cow in orewyn:world facing 45 10";
    let mut told = run(&mut ann, "look @e[type=cow]").await;
    if told.len() < 2 {
        told.extend(ann.until_said(|_, said| !said.is_empty()).await);
    }
    assert_eq!(told, [cow.to_owned(), format!("resolved {cow}")]);

    // The eyes of a standing player are 1.62 above the feet.
    let feet = run(&mut ann, "here").await;
    let y: f64 = feet[0]["at ".len()..feet[0].find(',').unwrap()]
        .parse()
        .unwrap();
    assert!(feet[0].ends_with("eyes false"), "{feet:?}");
    let told = run(&mut ann, "eyes here").await;
    assert_eq!(told, [format!("at {y:.2}, eyes true")]);
    let told = run(&mut ann, "eyes execute positioned ^ ^ ^ run here").await;
    assert_eq!(told, [format!("at {:.2}, eyes false", y + 1.62)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_answer_to_resolved_words_is_bounded() {
    let lists = Lists::new("values-bound");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let (instance, _dir) = on_ground(&lists).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    // With Ann, 513 entities: 128 lines of `@e` match 65,664.
    // A plugin summons into loaded chunks only.
    ann.wait(1000).await;
    // In parts: a plugin may ask only so much in one tick.
    for i in 0..512 {
        if i % 64 == 63 {
            seen_for_ticks(&instance, &mut ann.client, 2).await;
        }
        scene::summon(&instance, "armor_stand", [0.0, 70.0, 0.0], "");
    }
    // The console's commands run in their own time: ask until all of them have run.
    let deadline = clock::now() + Duration::from_secs(30);
    while run(&mut ann, "many 1").await != ["matched 513"] {
        assert!(
            clock::now() < deadline,
            "not all armor stands were summoned"
        );
    }
    assert_eq!(
        run(&mut ann, "many 128").await,
        ["The words match more than 65536 entities and players"]
    );
    assert_eq!(
        run(&mut ann, "many 129").await,
        ["At most 128 words are resolved at once"]
    );
    instance.shutdown().await;
}
