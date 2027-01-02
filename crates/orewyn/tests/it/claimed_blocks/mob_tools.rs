//! A plugin that runs a dispenser asks the core to shear or brush the mob in front, and learns
//! what the tool loses
//! ([ADR-4093](../../../../../docs/adr/ADR-4093-a-plugin-asks-for-shears-and-a-brush-on-a-mob.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;

use crate::common;
use common::building::{item, joined, providers, world};
use common::inventory::Player;
use common::mobs::dropped;
use common::plugins::{Dir, config, stage};
use common::scene;
use common::worlds::{entity_kind, others_until, seen};

const DISPENSING: &str = "id = \"test:dispensing\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:entities/any\",\n\
     \"host:inventory/read\", \"host:inventory/write\", \"host:log/write\"]\n\
     [blocks]\n\"minecraft:dispenser\" = [\"neighbour-change\", \"scheduled-tick\"]\n";

async fn start(dir: &Dir) -> Instance {
    common::logs::capture();
    let config = config(dir, &world("creative", 0.5, None));
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts")
}

#[tokio::test]
async fn a_plugin_that_runs_a_dispenser_shears_and_brushes_the_mob_in_front() {
    let dir = scene::add(stage(&[(
        "orewyn_test_dispensing",
        &[DISPENSING.to_owned()],
    )]));
    let instance = start(&dir).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // What each dispenser holds, the mob in front, and what the dispenser keeps: a stick for
    // each point of durability that the tool lost, and dirt where it took nothing.
    let cases = [
        ("shears", Some("sheep"), ("stick", 1)),
        ("brush", Some("armadillo"), ("stick", 16)),
        ("shears", None, ("dirt", 1)),
    ];
    let x = |i: usize| 3 * i32::try_from(i).unwrap() - 3;
    seen(&mut ann.client, 500).await;
    for (i, (held, mob, _)) in cases.iter().enumerate() {
        let dispenser = format!(
            "dispenser[facing=north]{{Items:[{{Slot:0b,id:\"minecraft:{held}\",count:1}}]}}"
        );
        scene::block(&instance, [x(i), 63, 1], &dispenser);
        if let Some(mob) = mob {
            let at = [f64::from(x(i)) + 0.5, 63.0, 0.5];
            scene::summon(&instance, mob, at, "{NoAI:1b}");
        }
    }
    let kind = entity_kind("armadillo");
    let there = |o: &Other| matches!(o, Other::Spawned { kind: k, .. } if *k == kind);
    others_until(&mut ann.client, |got| got.iter().any(there)).await;
    for i in 0..cases.len() {
        scene::block(&instance, [x(i), 63, 2], "redstone_block");
    }
    let (wool, scute) = (item("white_wool"), item("armadillo_scute"));
    others_until(&mut ann.client, |got| {
        let taken = dropped(got);
        taken.contains(&wool) && taken.contains(&scute)
    })
    .await;

    for (i, (.., (name, count))) in cases.iter().enumerate() {
        let keeps = Some((item(name), *count));
        ann.use_on([x(i), 63, 1]).await;
        let found = |p: &Player| {
            let screen = p.open.as_ref()?;
            Some(screen.at(0).map(|s| (s.item, s.count)))
        };
        ann.until(|p| found(p) == Some(keeps)).await;
        ann.close().await;
    }
    instance.shutdown().await;
}
