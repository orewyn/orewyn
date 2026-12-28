//! The cub of two tamed wolves: a client tells it to sit, so it has its parents' owner.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::fmt::Write as _;

use orewyn::net::auth::offline_uuid;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::Other;
use orewyn::vanilla::progress::DATA_VERSION;
use orewyn::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::schematic::{Entity, Schematic};

use super::is_baby;
use crate::common;
use crate::mobs_hurt::{spawned, until};
use common::building::{joined, start_plugins, with_mobs, world};
use common::plugins;

/// The flags of a tamed animal, and their bits.
const FLAGS: u8 = 18;
const SITS: i8 = 0x01;
const TAMED: i8 = 0x04;

/// A schematic of two standing wolves of `owner` that are in love, in hex. Vanilla's wolves
/// eat nothing here yet, and `summon` takes neither value.
fn wolves_in_love(owner: [u8; 16]) -> String {
    let (parts, _) = owner.as_chunks::<4>();
    let owner: Vec<i32> = parts.iter().map(|part| i32::from_be_bytes(*part)).collect();
    let data = NbtCompound::new()
        .with("Owner", Nbt::IntArray(owner))
        .with("Sitting", Nbt::Byte(0))
        .with("InLove", Nbt::Int(600));
    let version = i32::try_from(DATA_VERSION).unwrap();
    let mut schematic = Schematic::from_fn([1, 1, 1], version, |_, _, _| "minecraft:air").unwrap();
    schematic.entities = [0.5, 2.5]
        .map(|z| Entity {
            pos: [0.5, 0.0, z],
            id: "minecraft:wolf".to_owned(),
            data: encode_to_vec(&data),
        })
        .to_vec();
    let bytes = schematic.write().unwrap();
    let mut hex = String::new();
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

#[tokio::test]
async fn the_cub_of_tamed_wolves_takes_orders_from_their_owner() {
    let hex = wolves_in_love(offline_uuid("Ann").into_bytes());
    let dir = plugins::package_of("orewyn_test_templates")
        .settings("test:templates", &format!("paste = \"{hex}\""));
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start_plugins(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    // Within reach of where the wolves come.
    instance.command("tp Ann 12.5 63 2.5");
    ann.say("paste").await.unwrap();
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| spawned(s, "wolf").len() == 3).await;
    let cub = spawned(&seen, "wolf")[2];
    until(&mut ann, &mut seen, |s| is_baby(s, cub)).await;

    ann.use_entity(cub, InteractionHand::MainHand)
        .await
        .unwrap();
    let sits = (
        FLAGS,
        EntityDataValue::Byte {
            value: TAMED | SITS,
        },
    );
    until(&mut ann, &mut seen, |s| {
        s.iter().any(|o| {
            matches!(o, Other::Described { id, values }
                if *id == cub && values.contains(&sits))
        })
    })
    .await;
    instance.shutdown().await;
}
