//! Values through what happens to their owner: an item that is dropped, picked up, split and
//! stacked, a block that a piston moves, and a read of the wrong kind (ADR-0424).

use crate::common::scene;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, ItemStack, PlayerActionKind, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound};

use super::{ALL, Player, order, say, start, start_in};
use crate::common::building::{assert_blocks, dig, state_of};
use crate::common::holds::until_holds;

/// The first slot of the hotbar in the player's own window.
const FIRST: i16 = 36;

async fn right_click(ann: &mut Player, slot: i16) {
    ann.click(0, slot, 1, ContainerInput::Pickup).await;
    ann.wait(300).await;
}

async fn left_click(ann: &mut Player, slot: i16) {
    ann.pick(slot).await;
    ann.wait(300).await;
}

#[tokio::test]
async fn an_item_keeps_every_value_when_dropped_picked_up_split_and_stacked() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    let held = |counts: &[u8]| {
        let stacks: Vec<String> = counts.iter().map(|n| format!("{n}x[{ALL}]")).collect();
        stacks.join(" ")
    };
    order(&mut ann, "full").await;
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));

    dig(
        &mut ann.client,
        PlayerActionKind::DropAllItems,
        [0, 0, 0],
        0,
    )
    .await;
    ann.wait(100).await;
    assert_eq!(say(&mut ann, "holds").await, "");
    // It lies a few blocks ahead, where Ann walks to it.
    for z in 1..=5 {
        ann.client
            .move_to(0.5, 63.0, f64::from(z) + 0.5)
            .await
            .unwrap();
        ann.wait(600).await;
    }
    ann.until(|ann| ann.own.at(36).is_some()).await;
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));

    right_click(&mut ann, FIRST).await;
    left_click(&mut ann, FIRST + 1).await;
    assert_eq!(say(&mut ann, "holds").await, held(&[2, 2]));

    left_click(&mut ann, FIRST + 1).await;
    left_click(&mut ann, FIRST).await;
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));
    instance.shutdown().await;
}

/// A compound with its entries, and theirs, in reverse order: a vanilla client keeps them in no
/// order, so it sends them back in another one.
fn reversed(nbt: &Nbt) -> Nbt {
    let Nbt::Compound(compound) = nbt else {
        return nbt.clone();
    };
    Nbt::Compound(reversed_compound(compound))
}

fn reversed_compound(compound: &NbtCompound) -> NbtCompound {
    let mut entries: Vec<_> = compound.iter().collect();
    entries.reverse();
    entries
        .into_iter()
        .fold(NbtCompound::new(), |c, (k, v)| c.with(k, reversed(v)))
}

/// The item, count and components of the next stack that the client is told is in `FIRST`.
async fn told(ann: &mut Player) -> (i32, i32, Vec<DataComponent>) {
    loop {
        let packet = ann.client.recv_play();
        let stack = match packet.await.unwrap() {
            Clientbound::ContainerSetSlot(s) if s.slot == FIRST => s.item,
            Clientbound::ContainerSetContent(c) if c.container_id.0 == 0 => {
                let slot = usize::from(FIRST.unsigned_abs());
                c.items.get(slot).unwrap().clone()
            }
            _ => continue,
        };
        if let ItemStack::Stack {
            item,
            count,
            components,
        } = stack
        {
            return (item.0, count.0, components.changes.added);
        }
    }
}

#[tokio::test]
async fn an_item_that_a_creative_player_moves_keeps_every_value() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start_in(&save.path().join("world"), "Ann", "creative").await;
    ann.client.say("full").await.unwrap();
    let (item, count, mut components) = told(&mut ann).await;
    for component in &mut components {
        if let DataComponent::CustomData { value } = component {
            *value = reversed_compound(value);
        }
    }

    // What a creative client does to move a stack: it writes its own copy and clears the source.
    ann.client
        .set_creative_stack(FIRST + 1, item, count, components)
        .await
        .unwrap();
    ann.client
        .send_packet(&SetCreativeModeSlot {
            slot: FIRST,
            item: UntrustedItemStack::Empty,
        })
        .await
        .unwrap();
    ann.wait(300).await;
    assert_eq!(say(&mut ann, "holds").await, format!("{count}x[{ALL}]"));
    // What the plugin gives next is the same item, so the two stack.
    order(&mut ann, "full").await;
    assert_eq!(
        say(&mut ann, "holds").await,
        format!("{}x[{ALL}]", 2 * count)
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_that_a_piston_moves_loses_its_values() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    scene::block(&instance, [4, 63, 4], "gold_block");
    let gold = |at: [i32; 3]| {
        move |c: &TestClient| c.block_at(at[0], at[1], at[2]) == state_of("gold_block")
    };
    until_holds(&mut ann.client, gold([4, 63, 4])).await;
    order(&mut ann, "gmark").await;
    assert_eq!(say(&mut ann, "gread").await, "[Some(1), None]");

    scene::block(&instance, [3, 63, 4], "piston[facing=east]");
    scene::block(&instance, [2, 63, 4], "redstone_block");
    until_holds(&mut ann.client, gold([5, 63, 4])).await;
    assert_blocks(&ann.client, &[([5, 63, 4], state_of("gold_block"))]);
    assert_eq!(say(&mut ann, "gread").await, "[None, None]");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_read_of_another_kind_or_of_no_value_gets_nothing() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    order(&mut ann, "set").await;
    assert_eq!(say(&mut ann, "mistype").await, "None None None");
    instance.shutdown().await;
}
