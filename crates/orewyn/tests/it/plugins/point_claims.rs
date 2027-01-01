//! A plugin claims a bed for a mob: no other mob gets it until the first one gives it back,
//! dies or loses the block, also after a restart, which the save tells in vanilla's form.

use crate::common::clock::hurry;
use crate::common::scene;
use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::poi::PoiChunk;
use orewyn::tools::testclient::TestClient;

use crate::common;
use common::building::{joined, world};
use common::lists::run;
use common::plugins;
use common::portals::start;
use common::worlds::{message, seen};

const BED: &str = "3 63 5";
const BED_AT: [i32; 3] = [3, 63, 5];
const PIG: &str = "@e[type=pig,limit=1]";
const VILLAGER: &str = "@e[type=villager,limit=1]";

/// The free tickets of the bed in the save.
fn free_tickets(path: &Path) -> i32 {
    let regions = WorldFolder::new(path)
        .poi("minecraft:overworld", false)
        .unwrap();
    let nbt = regions.read_nbt(0, 0).unwrap().unwrap();
    let chunk = PoiChunk::decode(&nbt, "a test").unwrap();
    chunk.sections[&3].records().next().unwrap().free_tickets
}

/// Claims the bed for `mob` and checks what the plugin says.
async fn claim(ann: &mut TestClient, mob: &str, answer: &str) {
    let mut got = run(ann, &format!("claim {mob} {BED}")).await;
    for _ in 0..100 {
        if got.contains(&message("claimed")) || got.contains(&message("refused")) {
            break;
        }
        got.extend(seen(ann, 100).await);
    }
    assert!(
        got.contains(&message(answer)),
        "{mob}: no {answer}: {got:?}"
    );
}

#[tokio::test]
async fn a_bed_is_held_by_one_mob_until_it_lets_go() {
    hurry();
    let save = tempfile::tempdir().unwrap();
    let dir = scene::add(plugins::package_of("orewyn_test_claims"));
    let ops = dir.path.join("ops.json");
    let worlds = world("creative", 0.5, Some(save.path()));
    let config = plugins::config(&dir, &format!("ops-file = {ops:?}\n{worlds}"));

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");
    scene::block(&instance, BED_AT, "red_bed[part=head] strict");
    scene::summon(&instance, "pig", [1.0, 63.0, 3.0], "{NoAI:1b}");
    scene::summon(&instance, "villager", [2.0, 63.0, 3.0], "{NoAI:1b}");
    seen(&mut ann, 500).await;
    claim(&mut ann, PIG, "claimed").await;
    claim(&mut ann, VILLAGER, "refused").await;
    // Given back by the plugin.
    run(&mut ann, &format!("release {PIG} {BED}")).await;
    claim(&mut ann, VILLAGER, "claimed").await;
    // Free again when the holder dies.
    run(&mut ann, &format!("slay {VILLAGER}")).await;
    seen(&mut ann, 500).await;
    claim(&mut ann, PIG, "claimed").await;
    instance.shutdown().await;
    assert_eq!(free_tickets(save.path()), 0);

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");
    scene::summon(&instance, "villager", [2.0, 63.0, 3.0], "{NoAI:1b}");
    seen(&mut ann, 500).await;
    claim(&mut ann, VILLAGER, "refused").await;
    // The pig remembered its bed over the restart, so its death frees it.
    run(&mut ann, &format!("slay {PIG}")).await;
    seen(&mut ann, 500).await;
    claim(&mut ann, VILLAGER, "claimed").await;
    // A broken bed is free, and the mob that held it forgets it.
    scene::block(&instance, BED_AT, "air strict");
    scene::block(&instance, BED_AT, "red_bed[part=head] strict");
    scene::summon(&instance, "pig", [1.0, 63.0, 3.0], "{NoAI:1b}");
    seen(&mut ann, 500).await;
    claim(&mut ann, PIG, "claimed").await;
    run(&mut ann, &format!("slay {VILLAGER}")).await;
    seen(&mut ann, 500).await;
    instance.shutdown().await;
    assert_eq!(free_tickets(save.path()), 0);
}
