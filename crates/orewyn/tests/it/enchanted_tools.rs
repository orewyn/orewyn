//! What the enchantments on tools and armour do outside a fight (issue #664).

use crate::common::building::handled;
use crate::common::recipes;
use crate::common::scene;
use crate::common::scene_fight;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, EnchantmentLevel, PlayerActionKind, UntrustedComponentPatch,
    UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};

use crate::common;
use common::building::{item, joined, state_of, world};
use common::inventory::Player;

/// Numbers in the enchantment and attribute registries.
const BINDING: i32 = 2;
const EFFICIENCY: i32 = 8;
const MENDING: i32 = 23;
const VANISHING: i32 = 41;
pub(crate) const UNBREAKING: i32 = 40;
const MINING_EFFICIENCY: i32 = 24;

/// Puts an item with one enchantment and `damage` into a slot of the player's window.
pub(crate) async fn equip(
    instance: &Instance,
    ann: &mut Player,
    slot: i16,
    name: &str,
    (enchantment, level): (i32, i32),
    damage: i32,
) {
    scene::gamemode(instance, "Ann", "creative");
    let got = scene_fight::done(instance, &mut ann.client).await;
    ann.take(got);
    let levels = vec![EnchantmentLevel {
        enchantment: VarInt(enchantment),
        level: VarInt(level),
    }];
    let mut added = vec![Delimited(DataComponent::Enchantments {
        value: levels.try_into().unwrap(),
    })];
    if damage > 0 {
        added.push(Delimited(DataComponent::Damage {
            value: VarInt(damage),
        }));
    }
    let components = UntrustedComponentPatch {
        changes: Patch {
            added,
            removed: Vec::new(),
        },
    };
    let stack = UntrustedItemStack::Stack {
        count: VarInt(1),
        item: VarInt(item(name)),
        components,
    };
    let packet = SetCreativeModeSlot { slot, item: stack };
    ann.client.send_packet(&packet).await.unwrap();
    let got = handled(&mut ann.client).await;
    ann.take(got);
    scene::gamemode(instance, "Ann", "survival");
    let got = scene_fight::done(instance, &mut ann.client).await;
    ann.take(got);
    // The item's cooldown starts over when it comes into the hand.
    let stats = instance.kernel_stats();
    let ready = stats.ticks() + 6;
    ann.until(|_| stats.ticks() >= ready).await;
}

pub(crate) async fn ann(instance: &Instance) -> Player {
    Player::new(joined(instance, "Ann").await)
}

#[tokio::test]
async fn efficiency_is_told_to_the_client_and_shortens_the_dig() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    scene::block(&instance, [2, 63, 0], "obsidian");
    equip(
        &instance,
        &mut ann,
        36,
        "diamond_pickaxe",
        (EFFICIENCY, 5),
        0,
    )
    .await;
    // Level 5 adds 5 * 5 + 1.
    ann.until(|a| a.attributes.get(&MINING_EFFICIENCY) == Some(&vec![26.0]))
        .await;
    assert_eq!(ann.attributes.get(&MINING_EFFICIENCY), Some(&vec![26.0]));
    let block = [2, 63, 0];
    ann.client
        .dig(PlayerActionKind::StartDestroyBlock, block, BlockFace::Up, 1)
        .await
        .unwrap();
    ann.until_acked(1).await;
    // Without Efficiency this pickaxe needs 188 ticks, with it 44.
    let stats = instance.kernel_stats();
    let mined = stats.ticks() + 60;
    ann.until(|_| stats.ticks() >= mined).await;
    ann.client
        .dig(PlayerActionKind::StopDestroyBlock, block, BlockFace::Up, 2)
        .await
        .unwrap();
    ann.until_acked(2).await;
    assert_eq!(ann.client.block_at(2, 63, 0), state_of("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bound_item_stays_on_and_a_vanishing_one_is_gone_at_death() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    equip(&instance, &mut ann, 5, "carved_pumpkin", (BINDING, 1), 0).await;
    equip(&instance, &mut ann, 36, "stick", (VANISHING, 1), 0).await;
    ann.click(0, 5, 0, ContainerInput::Pickup).await;
    let got = handled(&mut ann.client).await;
    ann.take(got);
    let kept = |a: &Player| a.own.at(5).is_some() && a.own.cursor.is_none();
    ann.until(kept).await;
    ann.stays(400, kept).await;
    assert!(ann.own.at(5).is_some(), "{:?}", ann.own);
    assert!(ann.own.cursor.is_none(), "{:?}", ann.own);
    // Far below the world, where the void kills.
    scene::teleport(&instance, "Ann", [0.5, -200.0, 0.5]);
    ann.until(|a| a.own.at(5).is_none() && a.own.at(36).is_none())
        .await;
    // Both slots are empty: the pumpkin fell and the stick is nowhere.
    assert!(ann.own.at(5).is_none(), "{:?}", ann.own);
    assert!(ann.own.at(36).is_none(), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn mending_repairs_with_the_experience_of_a_furnace() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = scene::start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    for item in ["furnace", "ancient_debris", "coal"] {
        scene::give(&instance, "Ann", item, 1);
        let got = scene_fight::done(&instance, &mut ann.client).await;
        ann.take(got);
    }
    // In the off hand, where it stays while the furnace is used.
    equip(
        &instance,
        &mut ann,
        45,
        "diamond_pickaxe",
        (MENDING, 1),
        100,
    )
    .await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on([2, 62, 0]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([2, 63, 0]).await;
    ann.until(|a| a.open.is_some()).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.until(|a| a.open.as_ref().is_some_and(|s| s.at(2).is_some()))
        .await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.close().await;
    let repaired = |a: &Player| a.own.at(45).is_some_and(|s| s.damage == 96);
    ann.until(repaired).await;
    ann.stays(600, |a| repaired(a) && a.experience.is_none())
        .await;
    // Two points repair two of durability each.
    assert_eq!(ann.own.at(45).map(|s| s.damage), Some(96), "{:?}", ann.own);
    assert_eq!(ann.experience, None, "nothing is left for the bar");
    instance.shutdown().await;
}
