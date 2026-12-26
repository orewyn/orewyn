//! Mobs, which dispensers put there from spawn eggs, press plates and tilt big dripleaves.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common::building::{joined, passes, start, world};

#[tokio::test]
async fn others_see_a_mob_press_a_plate_and_tilt_a_big_dripleaf() {
    // Mobs stand on the blocks of worlds that move by vanilla's physics.
    let config =
        world("creative", 0.5, None) + "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";
    let instance = start(&config, "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    super::commands(
        &instance,
        &[
            "setblock 3 63 0 stone_pressure_plate",
            "setblock 6 62 0 clay",
            "setblock 6 63 0 big_dripleaf",
            "setblock 2 63 0 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1}]}",
            "setblock 6 63 1 dispenser[facing=north]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1}]}",
        ],
    );
    passes(&mut bob, [6, 63, 0], "big_dripleaf").await;

    super::commands(&instance, &["setblock 1 63 0 redstone_block"]);
    // Bob reads late, as under load: the plate and the tilt change again after a moment.
    tokio::time::sleep(Duration::from_secs(2)).await;
    passes(&mut bob, [3, 63, 0], "stone_pressure_plate[powered=true]").await;

    super::commands(&instance, &["setblock 6 63 2 redstone_block"]);
    tokio::time::sleep(Duration::from_secs(2)).await;
    passes(&mut bob, [6, 63, 0], "big_dripleaf[tilt=partial]").await;
    instance.shutdown().await;
}
