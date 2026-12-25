//! What the enchantments on tools and armour do outside a fight (issue #664).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, EnchantmentLevel, PlayerActionKind, UntrustedComponentPatch,
    UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};

use crate::common;
use common::building::{item, joined, start, state_of, world};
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
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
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
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
    ann.wait(300).await;
}

pub(crate) async fn ann(instance: &Instance) -> Player {
    Player::new(joined(instance, "Ann").await)
}

#[tokio::test]
async fn efficiency_is_told_to_the_client_and_shortens_the_dig() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    instance.command("setblock 2 63 0 obsidian");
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
    assert_eq!(ann.attributes.get(&MINING_EFFICIENCY), Some(&vec![26.0]));
    let block = [2, 63, 0];
    ann.client
        .dig(PlayerActionKind::StartDestroyBlock, block, BlockFace::Up, 1)
        .await
        .unwrap();
    // Without Efficiency this pickaxe needs 188 ticks, with it 44.
    ann.wait(3_000).await;
    ann.client
        .dig(PlayerActionKind::StopDestroyBlock, block, BlockFace::Up, 2)
        .await
        .unwrap();
    ann.wait(1_000).await;
    ann.wait(300).await;
    assert_eq!(ann.client.block_at(2, 63, 0), state_of("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bound_item_stays_on_and_a_vanishing_one_is_gone_at_death() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    equip(&instance, &mut ann, 5, "carved_pumpkin", (BINDING, 1), 0).await;
    equip(&instance, &mut ann, 36, "stick", (VANISHING, 1), 0).await;
    ann.click(0, 5, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert!(ann.own.at(5).is_some(), "{:?}", ann.own);
    assert!(ann.own.cursor.is_none(), "{:?}", ann.own);
    // Far below the world, where the void kills.
    instance.command("tp Ann 0.5 -200 0.5");
    ann.wait(4_000).await;
    // Both slots are empty: the pumpkin fell and the stick is nowhere.
    assert!(ann.own.at(5).is_none(), "{:?}", ann.own);
    assert!(ann.own.at(36).is_none(), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn mending_repairs_with_the_experience_of_a_furnace() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    for item in ["furnace", "ancient_debris", "coal"] {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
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
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(11_000).await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.wait(2_000).await;
    ann.close().await;
    // Two points repair two of durability each.
    assert_eq!(ann.own.at(45).map(|s| s.damage), Some(96), "{:?}", ann.own);
    assert_eq!(ann.experience, None, "nothing is left for the bar");
    instance.shutdown().await;
}
