//! A dispenser shoots a fire charge as a small fireball, which burns whom and what it hits
//! (issue #1009).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::minecarts::set_down;
use common::building::{assert_blocks, handled, joined, passes, start, state_of, world};
use common::worlds::{others_until, until};

/// The event that lights a TNT cart.
const LIT: i8 = 70;

/// Puts a dispenser of one fire charge at `x y z` and powers it.
fn shoot(instance: &Instance, [x, y, z]: [i32; 3], facing: &str) {
    instance.command(&format!(
        "setblock {x} {y} {z} dispenser[facing={facing}]{{Items:[{{Slot:0b,id:\"minecraft:fire_charge\",count:1}}]}}"
    ));
    instance.command(&format!("setblock {x} {y} {} redstone_block", z + 1));
}

fn healths(got: &[Fought]) -> Vec<f32> {
    let health = got.iter().filter_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    });
    health.collect()
}

/// Whether a later health is lower than the one before it.
fn lost(health: &[f32]) -> bool {
    health.windows(2).any(|w| w[1] < w[0])
}

#[tokio::test]
async fn a_fireball_hurts_whom_it_hits_and_sets_them_alight() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob, 1).await;
    shoot(&instance, [1, 63, 0], "east");
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let health = healths(&until(&mut bob, read, |got| lost(&healths(got))).await);
    // Five for the hit, then one for each second of the fire.
    assert_eq!(health.first(), Some(&15.0), "{health:?}");
    // Food heals in between, so look for a loss after the hit rather than at the end.
    assert!(lost(&health), "{health:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_fireball_lights_what_it_meets() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for command in [
        "setblock 6 63 0 stone",
        "setblock 6 63 3 campfire[lit=false]",
        "setblock 6 63 6 candle",
        "setblock 6 63 9 tnt",
    ] {
        instance.command(command);
    }
    passes(&mut ann, [6, 63, 9], "tnt").await;
    for z in [0, 9] {
        shoot(&instance, [1, 63, z], "east");
    }
    // A campfire and a candle are low, so their dispensers shoot from above, from so near
    // that the scatter of the shot cannot carry it past the thin candle.
    for z in [3, 6] {
        shoot(&instance, [6, 64, z], "down");
    }
    let fire = "fire[east=false,north=false,south=false,up=false,west=false]";
    for (at, want) in [
        ([5, 63, 0], fire),
        ([6, 63, 3], "campfire[lit=true]"),
        ([6, 63, 6], "candle[lit=true]"),
        ([6, 63, 9], "air"),
    ] {
        passes(&mut ann, at, want).await;
    }
    assert_blocks(
        &ann,
        &[
            ([5, 63, 0], state_of(fire)),
            ([6, 63, 0], state_of("stone")),
            ([6, 63, 3], state_of("campfire[lit=true]")),
            ([6, 63, 6], state_of("candle[lit=true]")),
            ([6, 63, 9], state_of("air")),
        ],
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_fireball_sets_off_a_tnt_cart() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "tnt_minecart").await;
    shoot(&instance, [2, 65, 2], "down");
    let got = others_until(&mut ann, |got| got.contains(&Other::Signalled(id, LIT))).await;
    assert!(got.contains(&Other::Signalled(id, LIT)), "{got:?}");
    instance.shutdown().await;
}
