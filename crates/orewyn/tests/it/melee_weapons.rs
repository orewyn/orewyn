//! The smash of a mace and the stab of a spear, with their enchantments (issue #704).

mod spear;

use crate::common::building::handled;
use crate::common::scene;
use std::time::Duration;

use crate::common::clock::InGame;
use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, MoveFlags, PlayerActionKind,
};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::common::worlds::others_until;
use crate::melee::{Duel, SURVIVAL, duel, duel_on, health, hurt, rest};
use crate::melee_enchanted::equip;

/// Numbers in the enchantment registry.
const DENSITY: i32 = 6;
const LUNGE: i32 = 21;
const WIND_BURST: i32 = 42;

/// The first hotbar slot in the player's window.
const HELD: i16 = 36;

/// A move that leaves the floor.
pub(crate) async fn leave_floor(ann: &mut TestClient, y: f64) {
    let flags = MoveFlags {
        on_ground: false,
        horizontal_collision: false,
    };
    let packet = MovePlayerPos {
        x: 0.5,
        y,
        z: 0.5,
        flags,
    };
    ann.send_packet(&packet).await.unwrap();
}

/// Tells the instance that the player is in the air at this height.
async fn fly(client: &mut TestClient, y: f64) {
    leave_floor(client, y).await;
    client.fought_in(Duration::from_millis(100)).await.unwrap();
}

/// Ann with a mace falls 1.6 blocks and hits Bob. Bob's health after it.
async fn smash(d: &mut Duel) -> f32 {
    // A mace is ready again after 34 ticks.
    rest(d, 40).await;
    fly(&mut d.ann, 65.6).await;
    fly(&mut d.ann, 64.0).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = hurt(&mut d.bob).await;
    *health(&got)
        .first()
        .unwrap_or_else(|| panic!("no hit: {got:?}"))
}

#[tokio::test]
async fn a_falling_mace_smashes_and_density_adds_to_it() {
    let mut d = duel("").await;
    // Density I adds half a point for each block.
    equip(&mut d, "Ann", HELD, "mace", DENSITY, 1).await;
    // The mace's 6 and 6.4 for the fall, and 0.8, critical.
    let left = smash(&mut d).await;
    assert!((left - 0.2).abs() < 0.01, "{left}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn wind_burst_lifts_the_one_who_smashes() {
    // A burst needs the shapes of blocks, as every explosion does.
    let shapes = "game-mode = \"survival\"\nphysics = \"vanilla:physics\"\n";
    let config = SURVIVAL.replace("game-mode = \"survival\"\n", shapes);
    // The duel's world has no floor, and with physics that is floating.
    let config = format!("allow-flight = true\n{config}");
    let plugins = common::clients::only("");
    let instance = common::plugins::start(&scene::add(plugins.clone()), &config).await;
    let mut d = duel_on(instance, 64.0).await;
    equip(&mut d, "Ann", HELD, "mace", WIND_BURST, 1).await;
    rest(&mut d, 40).await;
    fly(&mut d.ann, 65.6).await;
    fly(&mut d.ann, 64.0).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let lifted = |o: &Other| matches!(o, Other::Pushed(by) if by.1 > 0.5);
    let got = others_until(&mut d.ann, |got| got.iter().any(lifted)).await;
    assert!(got.iter().any(lifted), "{got:?}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_spear_stabs_along_the_look_and_lunge_throws_forward() {
    let mut d = duel("").await;
    d.bob.move_to(3.5, 64.0, 0.5).await.unwrap();
    handled(&mut d.bob).await;
    equip(&mut d, "Ann", HELD, "diamond_spear", LUNGE, 1).await;
    d.ann.look(-90.0, 0.0).await.unwrap();
    // A spear is ready again after some seconds.
    rest(&mut d, 70).await;
    d.ann
        .dig(PlayerActionKind::Stab, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    let forward = |o: &Other| matches!(o, Other::Pushed(by) if by.0 > 0.4);
    let pushed = others_until(&mut d.ann, |got| got.iter().any(forward)).await;
    let got = hurt(&mut d.bob).await;
    // The hand's 1 and the spear's 3.
    assert_eq!(health(&got).first(), Some(&16.0), "{got:?}");
    assert!(pushed.iter().any(forward), "{pushed:?}");
    d.instance.shutdown().await;
}
