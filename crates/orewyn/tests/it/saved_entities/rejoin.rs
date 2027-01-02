//! A player who leaves while riding takes the vehicle along, as vanilla's `RootVehicle`, and
//! sits on it again when they join (ADR-3938).

use std::io::Write;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use orewyn::instance::Instance;
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound, encode_to_vec};
use uuid::Uuid;

use super::{config, create, doubles, seen, stored, uuid_tag};
use crate::common::building::{joined, start};
use crate::common::worlds::{join, others_until};

const VEHICLE: Uuid = Uuid::from_u128(0x3938_0001);
const PIG: Uuid = Uuid::from_u128(0x3938_0002);
/// Where Ann and the vehicle are.
const AT: [f64; 3] = [0.5, 63.0, 0.5];

fn entity(id: &str, uuid: Uuid) -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{id}")))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles(AT))
}

fn player_file(world: &Path) -> std::path::PathBuf {
    let id = offline_uuid("Ann");
    world.join(format!("players/data/{id}.dat"))
}

/// Puts Ann on `vehicle` in her file, as vanilla writes it.
fn ride(world: &Path, vehicle: NbtCompound) {
    let path = player_file(world);
    let mut file = read_gzip_nbt(&path).unwrap();
    let held = NbtCompound::new()
        .with("Attach", uuid_tag(VEHICLE))
        .with("Entity", Nbt::Compound(vehicle));
    file.insert("RootVehicle", Nbt::Compound(held));
    // A file names its root compound, which the network form does not.
    let network = encode_to_vec(&file);
    let mut out = GzEncoder::new(Vec::new(), Compression::default());
    out.write_all(&[10, 0, 0]).unwrap();
    out.write_all(&network[1..]).unwrap();
    std::fs::write(path, out.finish().unwrap()).unwrap();
}

/// The vehicles that `got` shows near Ann's place, but not the riders that stand there too.
fn spawned(got: &[Other]) -> Vec<(i32, Uuid)> {
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, uuid, .. } if *uuid != PIG => Some((*id, *uuid)),
            _ => None,
        })
        .collect()
}

/// The vehicle that Ann joins on, which has `aboard` riders with her.
async fn joins_seated(instance: &Instance, aboard: usize) -> (TestClient, i32) {
    let (mut ann, _) = join(instance, "Ann").await;
    let sits = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Passengers { vehicle, riders } if riders.len() == aboard => Some(*vehicle),
            _ => None,
        })
    };
    let got = others_until(&mut ann, |got| sits(got).is_some()).await;
    let vehicle = sits(&got).unwrap_or_else(|| panic!("Ann is not seated: {got:?}"));
    (ann, vehicle)
}

/// Ann joins on the vehicle, leaves, joins again and is there after a restart, while Bob
/// sees one vehicle that comes and goes with her.
async fn rides_through_rejoins(vehicle: NbtCompound, aboard: usize) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    ride(&path, vehicle);

    let instance = start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob).await;
    for _ in 0..2 {
        let (ann, on) = joins_seated(&instance, aboard).await;
        let shown = |got: &[Other]| spawned(got).iter().any(|s| s.0 == on);
        let got = others_until(&mut bob, shown).await;
        assert!(shown(&got), "{got:?}");
        drop(ann);
        let gone = |got: &[Other]| {
            got.iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&on)))
        };
        let got = others_until(&mut bob, gone).await;
        assert!(gone(&got), "the vehicle leaves with Ann: {got:?}");
    }
    let (_ann, _) = joins_seated(&instance, aboard).await;
    instance.shutdown().await;

    let left = stored(&path);
    assert!(left.is_empty(), "no chunk has it: {left:?}");
    let file = read_gzip_nbt(&player_file(&path)).unwrap();
    let held = file.get("RootVehicle").and_then(Nbt::as_compound).unwrap();
    let attach = uuid_tag(VEHICLE);
    assert_eq!(held.get("Attach"), Some(&attach), "{held:?}");

    let instance = start(&config, "stone").await;
    joins_seated(&instance, aboard).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_rejoins_in_their_boat_with_the_pig_in_it() {
    let pig = orewyn::wire::NbtList::new(vec![Nbt::Compound(entity("pig", PIG))]).unwrap();
    let boat = entity("oak_boat", VEHICLE).with("Passengers", Nbt::List(pig));
    rides_through_rejoins(boat, 2).await;
}

#[tokio::test]
async fn a_player_rejoins_in_their_minecart() {
    rides_through_rejoins(entity("minecart", VEHICLE), 1).await;
}

#[tokio::test]
async fn a_player_rejoins_on_their_mount() {
    let pig = entity("pig", VEHICLE).with("PersistenceRequired", Nbt::Byte(1));
    rides_through_rejoins(pig, 1).await;
}
