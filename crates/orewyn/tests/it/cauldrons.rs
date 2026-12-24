//! What cauldrons do to the item of a survival player: it fills a bottle, washes dyed armour,
//! banners and shulker boxes, and keeps the rest of the stack.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BannerLayer, DataComponent, DyeColor};
use orewyn::tools::testclient::protocol::{IdOr, PrefixedVec};

use crate::common::building::{HOTBAR, item, joined, start, state_of, world};
use crate::common::inventory::Player;

/// The floor block under the cauldron, and the cauldron.
const CAULDRON: [i32; 3] = [2, 63, 0];

/// Ann in survival with one `name` of `count` and `components` in the first hotbar slot, and a
/// full water cauldron before her.
async fn ann(
    instance: &Instance,
    name: &str,
    count: i32,
    components: Vec<DataComponent>,
) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
    ann.client
        .set_creative_stack(HOTBAR, item(name), count, components)
        .await
        .unwrap();
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
    instance.command("setblock 2 63 0 water_cauldron[level=3]");
    ann.client.select_slot(0).await.unwrap();
    ann.wait(400).await;
    ann
}

/// The items that Ann holds, as (slot, item ID, count).
fn carried(ann: &Player) -> Vec<(usize, i32, i32)> {
    let slots = ann.own.slots.iter();
    slots.map(|(at, s)| (*at, s.item, s.count)).collect()
}

async fn click(ann: &mut Player) {
    ann.use_on(CAULDRON).await;
    ann.wait(400).await;
}

fn level(ann: &Player) -> Option<u32> {
    let [x, y, z] = CAULDRON;
    ann.client.block_at(x, y, z)
}

#[tokio::test]
async fn a_bottle_takes_water_and_leaves_the_other_bottles() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance, "glass_bottle", 3, Vec::new()).await;
    click(&mut ann).await;
    assert_eq!(level(&ann), state_of("water_cauldron[level=2]"));
    let slot = usize::try_from(HOTBAR).unwrap();
    assert_eq!(
        carried(&ann)[..2],
        [
            (slot, item("glass_bottle"), 2),
            (slot + 1, item("potion"), 1)
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn washing_takes_off_the_dye_and_the_top_pattern() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let red = DataComponent::DyedColor {
        value: 0x00B0_2E26_u32.cast_signed(),
    };
    let mut ann = ann(&instance, "leather_helmet", 1, vec![red]).await;
    click(&mut ann).await;
    assert_eq!(level(&ann), state_of("water_cauldron[level=2]"));
    let slot = usize::try_from(HOTBAR).unwrap();
    assert_eq!(carried(&ann), [(slot, item("leather_helmet"), 1)]);
    assert_eq!(ann.own.components, Vec::new());
    // A clean helmet washes nothing, and the water stays.
    click(&mut ann).await;
    assert_eq!(level(&ann), state_of("water_cauldron[level=2]"));

    let layer = |pattern| BannerLayer {
        pattern: IdOr::Id(pattern),
        color: DyeColor::Red,
    };
    let patterns = vec![layer(1), layer(2)];
    let banner = DataComponent::BannerPatterns {
        value: PrefixedVec::new(patterns).unwrap(),
    };
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
    ann.client
        .set_creative_stack(HOTBAR, item("white_banner"), 1, vec![banner])
        .await
        .unwrap();
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
    ann.wait(400).await;
    click(&mut ann).await;
    assert_eq!(level(&ann), state_of("water_cauldron[level=1]"));
    assert_eq!(ann.own.components.len(), 1, "{:?}", ann.own);
    click(&mut ann).await;
    assert_eq!(level(&ann), state_of("cauldron"));
    assert_eq!(ann.own.components, Vec::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dyed_shulker_box_becomes_a_plain_one() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance, "red_shulker_box", 1, Vec::new()).await;
    click(&mut ann).await;
    let slot = usize::try_from(HOTBAR).unwrap();
    assert_eq!(carried(&ann), [(slot, item("shulker_box"), 1)]);
    instance.shutdown().await;
}
