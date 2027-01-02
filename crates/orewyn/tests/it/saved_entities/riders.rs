//! Who rides a boat or a minecart is saved with it, as vanilla's `Passengers`, and sits in it
//! after the chunk loads again and after a restart (ADR-3719).

use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use super::{
    DIMENSION, appeared, comes_back, config, create, doubles, seen, uuid_tag, version, write,
};
use crate::common::building::{joined, start};
use crate::common::worlds::others_until;
use orewyn::instance::Instance;

const BOAT: Uuid = Uuid::from_u128(0x3719_0001);
const PIG: Uuid = Uuid::from_u128(0x3719_0002);
const CART: Uuid = Uuid::from_u128(0x3719_0003);
const COW: Uuid = Uuid::from_u128(0x3719_0004);
/// Each vehicle and who sits in it.
const PAIRS: [(Uuid, Uuid); 2] = [(BOAT, PIG), (CART, COW)];

fn entity(id: &str, uuid: Uuid, at: [f64; 3]) -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{id}")))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles(at))
}

fn carrying(vehicle: NbtCompound, rider: NbtCompound) -> NbtCompound {
    let riders = NbtList::new(vec![Nbt::Compound(rider)]).unwrap();
    vehicle.with("Passengers", Nbt::List(riders))
}

/// The ID of the entity of `uuid`; a boat and a minecart have a UUID of this run.
fn id_of(got: &[Other], uuid: Uuid) -> Option<i32> {
    appeared(got, uuid).map(|(id, ..)| id)
}

fn id_at(got: &[Other], x: f64) -> Option<i32> {
    got.iter().find_map(|o| match o {
        Other::Spawned { id, position, .. } if (position.0 - x).abs() < 0.01 => Some(*id),
        _ => None,
    })
}

/// Whether `got` shows both vehicles, each with its rider.
fn seated(got: &[Other]) -> bool {
    [(3.5, PIG), (6.5, COW)].into_iter().all(|(x, rider)| {
        let (Some(vehicle), Some(rider)) = (id_at(got, x), id_of(got, rider)) else {
            return false;
        };
        got.contains(&Other::Passengers {
            vehicle,
            riders: vec![rider],
        })
    })
}

/// Leaves the spawn and returns, and reads until both ride: what is there at a join is told
/// while the client joins.
async fn comes_back_seated(instance: &Instance, ann: &mut TestClient) {
    let mut got = comes_back(instance, ann, "Ann").await;
    let all = |more: &[Other]| [got.as_slice(), more].concat();
    let more = others_until(ann, |more| seated(&all(more))).await;
    got.extend(more);
    assert!(seated(&got), "{got:?}");
}

async fn sits(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    seen(&mut ann).await;
    comes_back_seated(instance, &mut ann).await;
    ann
}

/// The riders of each stored vehicle of the first chunk, and how many entities it has.
fn stored(path: &Path) -> (Vec<Uuid>, usize) {
    let folder = WorldFolder::new(path);
    let mut regions = folder.entities(DIMENSION, false).unwrap();
    let chunk = EntityChunk::load(&mut regions, 0, 0, version())
        .unwrap()
        .expect("the chunk has entities");
    let mut riders = Vec::new();
    for entity in &chunk.entities {
        for rider in &entity.passengers {
            let parts = rider.base.uuid.expect("a rider has a UUID");
            let mut bytes = [0; 16];
            for (out, part) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(parts) {
                *out = part.to_be_bytes();
            }
            riders.push(Uuid::from_bytes(bytes));
        }
    }
    riders.sort_unstable();
    (riders, chunk.entities.len())
}

#[tokio::test]
async fn riders_of_a_boat_and_a_minecart_sit_there_after_a_reload_and_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    // As vanilla writes them: the rider is in the vehicle.
    let boat = entity("oak_boat", BOAT, [3.5, 63.0, 6.5]);
    let cart = entity("minecart", CART, [6.5, 63.0, 6.5]);
    write(
        &path,
        &[
            carrying(boat, entity("pig", PIG, [3.5, 63.0, 6.5])),
            carrying(cart, entity("cow", COW, [6.5, 63.0, 6.5])),
        ],
    );

    let instance = start(&config, "stone").await;
    let mut ann = sits(&instance).await;
    // The chunk leaves and is read again.
    comes_back_seated(&instance, &mut ann).await;
    instance.shutdown().await;
    assert_eq!(
        stored(&path),
        (vec![PIG, COW], PAIRS.len()),
        "the riders are saved in their vehicles, and only there"
    );

    let instance = start(&config, "stone").await;
    sits(&instance).await;
    instance.shutdown().await;
}
