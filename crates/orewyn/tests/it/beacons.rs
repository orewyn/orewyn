//! Beacons and conduits: what a client sees on a beacon and which effects each gives.

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use crate::common;

use common::building::{joined, registry_id, start, world};
use common::inventory::{Player, some};
use common::worlds::seen_until;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Effected, Seen, TestClient};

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

/// The amplifier, the duration and whether it is ambient, of the next start of `name`.
async fn given(player: &mut Player, name: &str) -> (i32, i32, bool) {
    let id = effect(name);
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        let got = player.client.effected_in(Duration::from_millis(500)).await;
        for event in got.unwrap() {
            if let Effected::Started {
                effect,
                amplifier,
                duration,
                flags,
            } = event
                && effect == id
            {
                return (amplifier, duration, flags & 1 != 0);
            }
        }
        assert!(clock::now() < deadline, "no {name}");
    }
}

#[tokio::test]
async fn a_paid_beacon_gives_its_power_and_keeps_it_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    // Without light every block lets a beam pass.
    let config = world("survival", 0.5, Some(&dir.path().join("world")))
        + "lighting = \"vanilla:lighting\"\n";
    let instance = start(&config, "stone").await;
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
    let (amplifier, duration, ambient) = given(&mut ann, "speed").await;
    assert_eq!((amplifier, ambient), (0, true));
    assert!((200..=220).contains(&duration), "{duration}");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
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
    let instance = start(&config, "stone").await;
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
async fn a_full_pyramid_doubles_a_power_and_payment_left_in_it_is_dropped() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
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
    let (amplifier, duration, _) = given(&mut ann, "speed").await;
    assert_eq!(amplifier, 1);
    assert!((300..=340).contains(&duration), "{duration}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_framed_conduit_gives_conduit_power_to_a_player_in_water() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("fill 1 66 -1 3 68 1 water");
    instance.command("setblock 2 67 0 conduit");
    // The three rings of the frame, five blocks wide.
    for a in -2_i32..=2 {
        for b in -2_i32..=2 {
            if a.abs() == 2 || b.abs() == 2 {
                instance.command(&format!("setblock {} {} 0 prismarine", 2 + a, 67 + b));
                instance.command(&format!("setblock {} 67 {b} prismarine", 2 + a));
                instance.command(&format!("setblock 2 {} {b} prismarine", 67 + a));
            }
        }
    }
    // Ann stands in water.
    instance.command("setblock 0 63 0 water");
    let (amplifier, duration, ambient) = given(&mut ann, "conduit_power").await;
    assert_eq!((amplifier, ambient), (0, true));
    assert!((220..=260).contains(&duration), "{duration}");
    instance.shutdown().await;
}
