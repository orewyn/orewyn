//! Droppers and dispensers in a running instance: a second player hears them and sees what
//! they shoot and spawn.

pub mod data;
mod equipment;
mod fireballs;
mod gear;
mod shears;

use crate::common;

use common::building::{assert_blocks, joined, passes, start, state_of, world};
use common::mobs::spawned;
use common::worlds::{entity_kind, nothing_for, until, watch};
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

const DISPENSER: (i32, i32, i32) = (2, 63, 0);

/// The level events at the dispenser, in the order that they arrived.
fn events(seen: &[Seen]) -> Vec<(i32, i32)> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::LevelEvent(event, DISPENSER, data, _) => Some((*event, *data)),
            _ => None,
        })
        .collect()
}

/// The first `n` level events at the dispenser. No more of them follow.
async fn events_until(client: &mut TestClient, n: usize) -> Vec<(i32, i32)> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| events(got).len() >= n).await;
    let more = |s: &Seen| matches!(s, Seen::LevelEvent(_, DISPENSER, ..));
    nothing_for(client, 1_000, more).await;
    events(&got)
}

#[tokio::test]
async fn a_second_player_hears_a_dispense_and_an_empty_one() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("setblock 2 63 0 dispenser[facing=up]");
    instance.command("setblock 3 63 0 redstone_block");
    // Empty: the click of an empty one, and nothing else.
    assert_eq!(events_until(&mut bob, 1).await, [(1001, 0)]);

    instance.command("setblock 3 63 0 air");
    instance.command("setblock 2 63 0 air");
    instance.command(
        "setblock 2 63 0 dropper[facing=up]{Items:[{Slot:0b,id:\"minecraft:dirt\",count:1}]}",
    );
    passes(&mut bob, [2, 63, 0], "dropper[facing=up]").await;
    instance.command("setblock 3 63 0 redstone_block");
    // The click and the smoke upwards.
    assert_eq!(events_until(&mut bob, 2).await, [(1000, 0), (2000, 1)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_player_sees_what_a_dispenser_shoots_and_spawns() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let cases = [
        ("armor_stand", "armor_stand"),
        ("pig_spawn_egg", "pig"),
        // The spawn cycle does not know a villager, so it has no size there.
        ("villager_spawn_egg", "villager"),
        ("arrow", "arrow"),
        ("spectral_arrow", "spectral_arrow"),
        ("blue_egg", "egg"),
        ("ice_ball", "ice_ball"),
        ("tnt", "tnt"),
        ("splash_potion", "splash_potion"),
        ("lingering_potion", "lingering_potion"),
        ("experience_bottle", "experience_bottle"),
        ("wind_charge", "wind_charge"),
        ("firework_rocket", "firework_rocket"),
        ("fire_charge", "small_fireball"),
    ];
    for (i, (item, _)) in cases.iter().enumerate() {
        let x = 2 + 2 * i32::try_from(i).unwrap();
        instance.command(&format!(
            "setblock {x} 63 0 dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}"
        ));
    }
    passes(&mut bob, [28, 63, 0], "dispenser[facing=up]").await;
    for (i, (item, kind)) in cases.iter().enumerate() {
        let x = 2 + 2 * i32::try_from(i).unwrap();
        instance.command(&format!("setblock {x} 63 1 redstone_block"));
        let got = watch(&instance, &mut bob, |got| spawned(got, kind) > 0).await;
        assert_eq!(spawned(&got, kind), 1, "{item}: {got:?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_egg_puts_its_mob_on_a_block_in_front_and_keeps_a_monster_from_peace() {
    // Vanilla's mobs come to the worlds that move by vanilla's physics.
    let config =
        world("creative", 0.5, None) + "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";
    let instance = start(&config, "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("difficulty peaceful");
    instance.command("setblock 3 63 0 stone");
    instance.command(
        "setblock 2 63 0 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:pig_spawn_egg\",count:1}]}",
    );
    instance.command(
        "setblock 6 63 0 dispenser[facing=up]{Items:[{Slot:0b,id:\"minecraft:zombie_spawn_egg\",count:1}]}",
    );
    passes(&mut bob, [6, 63, 0], "dispenser[facing=up]").await;
    instance.command("setblock 2 63 1 redstone_block");
    instance.command("setblock 6 63 1 redstone_block");
    // The cow that `watch` summons last is not of this test.
    let got = watch(&instance, &mut bob, |got| spawned(got, "pig") > 0).await;
    let appeared: Vec<(i32, f64)> = got
        .iter()
        .filter_map(|o| match o {
            Other::Spawned { kind, position, .. } if *kind != entity_kind("cow") => {
                Some((*kind, position.1))
            }
            _ => None,
        })
        .collect();
    // The pig stands on the stone, and no zombie appears.
    assert_eq!(appeared, [(entity_kind("pig"), 64.0)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_player_sees_mud_powder_snow_and_an_emptied_hive() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let water =
        ",components:{\"minecraft:potion_contents\":{potion:\"minecraft:water\"}}".to_owned();
    let cases = [
        ("potion", water, "dirt", "mud"),
        ("powder_snow_bucket", String::new(), "air", "powder_snow"),
        (
            "shears",
            String::new(),
            "beehive[honey_level=5]",
            "beehive[facing=north,honey_level=0]",
        ),
    ];
    let front = |i: usize| [2 + 2 * i32::try_from(i).unwrap(), 63, 0];
    for (i, (item, components, before, _)) in cases.iter().enumerate() {
        let [x, ..] = front(i);
        instance.command(&format!("setblock {x} 63 0 {before}"));
        instance.command(&format!(
            "setblock {x} 63 1 dispenser[facing=north]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1{components}}}]}}"
        ));
    }
    passes(&mut bob, [6, 63, 1], "dispenser[facing=north]").await;
    for i in 0..cases.len() {
        let [x, ..] = front(i);
        instance.command(&format!("setblock {x} 63 2 redstone_block"));
    }
    for (i, case) in cases.iter().enumerate() {
        passes(&mut bob, front(i), case.3).await;
    }
    let wanted: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(i, case)| (front(i), state_of(case.3)))
        .collect();
    assert_blocks(&bob, &wanted);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispensed_splash_potion_hurts_the_player_that_it_bursts_on() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(0.5, 63.0, 0.5).await.unwrap();
    let harming = "components:{\"minecraft:potion_contents\":{potion:\"minecraft:harming\"}}";
    instance.command(&format!(
        "setblock 2 63 0 dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:splash_potion\",count:1,{harming}}}]}}"
    ));
    passes(&mut bob, [2, 63, 0], "dispenser[facing=west]").await;
    instance.command("setblock 3 63 0 redstone_block");
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    let got = until(&mut bob, read, |got| got.iter().any(hurt)).await;
    assert!(got.iter().any(hurt), "{got:?}");
    instance.shutdown().await;
}

const BUCKETS: [&str; 7] = [
    "cod",
    "salmon",
    "pufferfish",
    "tropical_fish",
    "axolotl",
    "tadpole",
    "sulfur_cube",
];

#[tokio::test]
async fn a_dispenser_lets_the_mob_of_a_bucket_out_into_its_water() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let x = |i: usize| 2 + 2 * i32::try_from(i).unwrap();
    for (i, kind) in BUCKETS.iter().enumerate() {
        instance.command(&format!(
            "setblock {} 63 0 dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:{kind}_bucket\",count:1}}]}}",
            x(i)
        ));
    }
    passes(
        &mut bob,
        [x(BUCKETS.len() - 1), 63, 0],
        "dispenser[facing=up]",
    )
    .await;
    for (i, kind) in BUCKETS.iter().enumerate() {
        instance.command(&format!("setblock {} 63 1 redstone_block", x(i)));
        let got = watch(&instance, &mut bob, |got| spawned(got, kind) > 0).await;
        assert_eq!(spawned(&got, kind), 1, "{kind}: {got:?}");
        assert_blocks(&bob, &[([x(i), 64, 0], state_of("water"))]);
    }
    instance.shutdown().await;
}
