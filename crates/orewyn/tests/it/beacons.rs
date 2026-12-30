//! Beacons: what a client sees on the screen and pays there.

use crate::common::clock;
use std::time::Duration;

use crate::common;

use common::building::{joined, registry_id, world};
use common::inventory::{Player, some};
use common::setups::start_claiming;
use common::worlds::seen_until;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, TestClient};

const BEACON: [i32; 3] = [2, 63, 0];
/// A block high above the beacon.
const ABOVE: &str = "2 70 0";

fn effect(name: &str) -> i32 {
    registry_id("mob_effect", name)
}

/// A pyramid of `layers` layers of iron under the beacon.
fn pyramid(instance: &Instance, layers: i32) {
    for r in 1..=layers {
        let y = 63 - r;
        let (west, east) = (2 - r, 2 + r);
        instance.command(&format!("fill {west} {y} {} {east} {y} {r} iron_block", -r));
    }
}

/// Uses the beacon again and again until its screen shows `levels` layers.
async fn open_with_levels(player: &mut Player, levels: i16) {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        player.use_on(BEACON).await;
        assert_eq!(
            player.opened.expect("a screen").1,
            registry_id("menu", "beacon")
        );
        player.until(|p| p.data.contains_key(&2)).await;
        if player.data[&0] == levels {
            return;
        }
        assert!(clock::now() < deadline, "{:?}", player.data);
        player.close().await;
    }
}

/// Pays the open beacon with the iron ingot in the first hotbar slot and chooses.
async fn choose(player: &mut Player, primary: &str, secondary: Option<&str>) {
    let window = player.window();
    // The payment slot and 27 main slots are before the hotbar. The slot takes one of the
    // stack, and the rest goes back.
    let pickup = ContainerInput::Pickup;
    player.until(|p| p.screen().at(28).is_some()).await;
    player.click(window, 28, 0, pickup).await;
    player.until(|p| p.screen().cursor.is_some()).await;
    player.click(window, 0, 0, pickup).await;
    player.until(|p| p.screen().at(0).is_some()).await;
    // Every click is answered with the screen.
    player.open = None;
    player.click(window, 28, 0, pickup).await;
    player.until(|p| p.open.is_some()).await;
    let secondary = secondary.map(effect);
    player
        .client
        .set_beacon(Some(effect(primary)), secondary)
        .await
        .unwrap();
}

/// Takes the payment up and puts it back. The instance answers both, so it has handled what
/// was sent before, and the payment was still there.
async fn payment_kept(player: &mut Player) {
    let window = player.window();
    player.click(window, 0, 0, ContainerInput::Pickup).await;
    player.until(|p| p.screen().cursor.is_some()).await;
    player.click(window, 0, 0, ContainerInput::Pickup).await;
    let back = |p: &Player| p.screen().cursor.is_none() && p.screen().at(0).is_some();
    player.until(back).await;
}

#[tokio::test]
async fn a_paid_beacon_keeps_its_power_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    // Without light every block lets a beam pass.
    let config = world("survival", 0.5, Some(&dir.path().join("world")))
        + "lighting = \"vanilla:lighting\"\n";
    let (instance, _dir) = start_claiming("beacon", "beacon", &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    pyramid(&instance, 1);
    // Stone above stops the beam.
    instance.command(&format!("setblock {ABOVE} stone"));
    instance.command("setblock 2 63 0 beacon");
    instance.command("give Ann iron_ingot 2");
    ann.wait(4500).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BEACON).await;
    ann.until(|p| p.data.contains_key(&2)).await;
    assert_eq!(ann.data[&0], 0);
    ann.close().await;

    // Glass lets the beam pass.
    instance.command(&format!("setblock {ABOVE} glass"));
    open_with_levels(&mut ann, 1).await;
    // A power that one layer does not allow costs nothing.
    choose(&mut ann, "strength", None).await;
    payment_kept(&mut ann).await;
    assert_eq!(
        (ann.data[&1], ann.screen().at(0)),
        (0, some("iron_ingot", 1))
    );
    ann.client
        .set_beacon(Some(effect("speed")), None)
        .await
        .unwrap();
    ann.until(|p| i32::from(p.data[&1]) == effect("speed") + 1)
        .await;
    ann.until(|p| p.screen().at(0).is_none()).await;
    ann.close().await;
    drop(ann);
    instance.shutdown().await;

    let (instance, _dir) = start_claiming("beacon", "beacon", &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.select_slot(8).await.unwrap();
    open_with_levels(&mut ann, 1).await;
    assert_eq!(i32::from(ann.data[&1]), effect("speed") + 1);
    instance.shutdown().await;
}

/// A screen that stayed open through the switch to spectator spends no payment (#1944).
#[tokio::test]
async fn a_spectator_pays_no_beacon() {
    let config = world("survival", 0.5, None) + "lighting = \"vanilla:lighting\"\n";
    let (instance, _dir) = start_claiming("beacon", "beacon", &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    pyramid(&instance, 1);
    instance.command("setblock 2 63 0 beacon");
    instance.command("give Ann iron_ingot 1");
    ann.wait(4500).await;
    ann.client.select_slot(8).await.unwrap();
    open_with_levels(&mut ann, 1).await;
    // Pays, but chooses a power that one layer does not allow.
    choose(&mut ann, "strength", None).await;
    payment_kept(&mut ann).await;
    instance.command("gamemode spectator Ann");
    let spectates = |_: &TestClient, got: &[Seen]| got.contains(&Seen::GameMode(3));
    let got = seen_until(&mut ann.client, spectates).await;
    ann.take(got);

    // A spectator's choice is answered with the screen as it is.
    ann.open = None;
    ann.client
        .set_beacon(Some(effect("speed")), None)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    let unpaid = |p: &Player| p.data[&1] == 0 && p.screen().at(0) == some("iron_ingot", 1);
    ann.stays(500, unpaid).await;
    assert_eq!(
        (ann.data[&1], ann.screen().at(0)),
        (0, some("iron_ingot", 1))
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_full_pyramid_takes_a_doubled_power_and_drops_payment_left_in_it() {
    let (instance, _dir) = start_claiming("beacon", "beacon", &world("survival", 0.5, None)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    pyramid(&instance, 4);
    instance.command("setblock 2 63 0 beacon");
    instance.command("give Ann iron_ingot 2");
    ann.wait(300).await;
    ann.client.select_slot(8).await.unwrap();
    open_with_levels(&mut ann, 4).await;
    choose(&mut ann, "speed", Some("speed")).await;
    let paid = |p: &Player| i32::from(p.data[&2]) == effect("speed") + 1;
    ann.until(|p| paid(p) && p.screen().at(0).is_none()).await;
    assert_eq!(i32::from(ann.data[&2]), effect("speed") + 1);
    // The second ingot goes into the slot by a shift click, as it is a single one now, and
    // falls out when the screen closes.
    let window = ann.window();
    ann.click(window, 28, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.screen().at(0).is_some()).await;
    ann.close().await;
    assert_eq!(ann.own.total(common::building::item("iron_ingot")), 0);
    instance.shutdown().await;
}
