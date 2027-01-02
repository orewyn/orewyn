//! Levitating, standing on a block and being in a structure earn advancements
//! (issue #1341).

use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::generated::types::InteractionHand;

use super::{earned, saved};
use crate::common::building::{joined, mob_world, plain, world};
use crate::common::flat::flat;
use crate::common::worlds::seen;
use crate::environment::teleported;
use crate::spawning::structures::Built;

/// Towards positive x.
const EAST: f32 = -90.0;

#[tokio::test]
async fn floating_up_far_enough_earns_great_view_from_up_here() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("effect give Ann levitation 60");
    seen(&mut ann, 600).await;
    teleported(&instance, &mut ann, 130.0).await;
    seen(&mut ann, 600).await;
    drop(ann);
    instance.shutdown().await;

    earned(&saved(&folder), "end/levitate", "levitated");
}

#[tokio::test]
async fn standing_on_powder_snow_in_leather_boots_earns_light_as_a_rabbit() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 62 0 powder_snow");
    instance.command("give Ann leather_boots");
    seen(&mut ann, 600).await;
    // Using boots puts them on.
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
    seen(&mut ann, 600).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // Long enough for the second that `location` waits for.
    seen(&mut ann, 2_000).await;
    drop(ann);
    instance.shutdown().await;

    earned(
        &saved(&folder),
        "adventure/walk_on_powder_snow_with_leather_boots",
        "walk_on_powder_snow_with_leather_boots",
    );
}

#[tokio::test]
async fn standing_in_a_fortress_earns_a_terrible_fortress() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let built = Arc::new(Built {
        flat: flat(),
        id: "minecraft:fortress",
        start: 0,
    });
    let providers = WorldProviders::default().generator("test:flat", built);
    let text = format!(
        "{}storage = \"vanilla:anvil\"\npath = {:?}\n",
        mob_world("creative"),
        folder.display()
    );
    let instance = Instance::start_full(&plain(&text), Vec::new(), None, &providers)
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 3_000).await;
    drop(ann);
    instance.shutdown().await;

    earned(&saved(&folder), "nether/find_fortress", "fortress");
}
