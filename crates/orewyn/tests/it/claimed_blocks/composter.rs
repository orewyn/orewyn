//! A composter that a plugin claims for `compost`: what a hopper and another plugin put in goes
//! to `test:movers`, and the rule of the core is not asked
//! ([ADR-3422](../../../../../docs/adr/ADR-3422-plugins-say-what-goes-into-a-composter.md)).

use orewyn::instance::Instance;

use crate::common;
use common::building::{joined, providers, state_of, world};
use common::inventory::{Player, some};
use common::packages::read;
use common::plugins::{Dir, config, packages_of};
use common::scene;

/// What the package of the movers imports.
const PERMS: [&str; 9] = [
    "host:blocks/behaviour",
    "host:blocks/read",
    "host:inventory/read",
    "host:inventory/write",
    "host:recipes/read",
    "host:log/write",
    "host:entities/write",
    "host:players/read",
    "host:progress/write",
];

/// The movers with no claim but the composter, so that the hopper is the core's.
fn movers() -> String {
    format!(
        "id = \"test:movers\"\nversion = \"1.0.0\"\n[permissions]\nrequest = {PERMS:?}\n\
         [blocks]\n\"minecraft:composter\" = [\"compost\"]\n"
    )
}

/// The inventory plugin, whose `stock` writes a pumpkin pie into the composter, the movers and
/// the scene plugin.
fn plugins() -> Dir {
    let dir = packages_of(&["orewyn_test_inventory", "orewyn_test_scene"])
        .toggle("test:kit", true)
        .toggle("test:editor", false)
        .approve("test:movers", &PERMS);
    let movers = read("test/plugins/target/wasm32-wasip2/release/orewyn_test_movers.wasm");
    let movers = orewyn::plugin::wasm_with_manifests(&movers, &self::movers());
    std::fs::write(dir.path.join("movers.wasm"), movers).unwrap();
    dir
}

#[tokio::test]
async fn the_claimant_says_what_goes_into_a_composter() {
    common::logs::capture();
    let dir = plugins();
    let config = config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::block(&instance, [2, 63, -2], "minecraft:composter");
    scene::block(&instance, [2, 64, -2], "minecraft:hopper");
    // The core would compost the seeds and not the cobblestone.
    scene::put(&instance, [2, 64, -2], 0, "wheat_seeds");
    scene::put(&instance, [2, 64, -2], 1, "cobblestone");
    let shows = |p: &Player, state: &str| p.client.block_at(2, 63, -2) == state_of(state);
    ann.until(|p| shows(p, "composter[level=2]")).await;
    ann.use_on([2, 64, -2]).await;
    ann.until_shows(&[(0, some("wheat_seeds", 1)), (1, None)])
        .await;
    ann.close().await;

    ann.client.say("stock").await.unwrap();
    ann.until(|p| shows(p, "composter[level=4]")).await;
    instance.shutdown().await;
}
