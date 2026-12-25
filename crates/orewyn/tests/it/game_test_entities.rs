//! The entities of a test's structure, and its **Export** button.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeSet;

use orewyn::instance::Instance;
use orewyn::storage::anvil::read_structure;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, Rotation, TestInstanceAction, TestInstanceData, TestInstanceStatus, Vec3i,
};
use orewyn::tools::testclient::protocol::{Identifier, VarInt};
use orewyn::tools::testclient::{ShownEntity, TestClient};
use uuid::Uuid;

use crate::block_based_tests::{AT, pack, placed, press};
use crate::common::building::{item, place};
use crate::common::worlds::{entity_kind, message, seen};

const TEST: &str = "acme:saved";
const SIZE: [i32; 3] = [5, 3, 5];
const KINDS: [&str; 3] = ["cow", "armor_stand", "minecart"];

/// A mob, an armour stand and a minecart on a floor under the box, which starts at
/// [1, 64, 3]. Ann places them with a sequence from `sequence` on.
async fn summon(instance: &Instance, ann: &mut TestClient, sequence: i32) {
    instance.command("fill 1 63 3 5 63 7 stone");
    instance.command("summon cow 2.5 64 4.5");
    place(ann, "rail", [3, 63, 5], sequence).await;
    ann.set_creative_slot(36, item("minecart")).await.unwrap();
    ann.use_item_on([3, 64, 5], BlockFace::Up, sequence + 1)
        .await
        .unwrap();
    ann.set_creative_slot(36, item("armor_stand"))
        .await
        .unwrap();
    ann.use_item_on([4, 63, 4], BlockFace::Up, sequence + 2)
        .await
        .unwrap();
    seen(ann, 600).await;
}

/// Primed TNT in the box.
async fn prime(ann: &mut TestClient, sequence: i32) {
    place(ann, "tnt", [2, 63, 5], sequence).await;
    seen(ann, 300).await;
    place(ann, "redstone_block", [1, 63, 5], sequence + 1).await;
    seen(ann, 300).await;
}

fn shown(client: &TestClient, kind: &str) -> Vec<ShownEntity> {
    let kind = entity_kind(kind);
    client
        .entities()
        .filter(|e| e.kind == kind)
        .cloned()
        .collect()
}

fn uuids(client: &TestClient) -> BTreeSet<Uuid> {
    KINDS
        .iter()
        .flat_map(|k| shown(client, k))
        .map(|e| e.uuid)
        .collect()
}

async fn press_ignoring(client: &mut TestClient, action: TestInstanceAction) {
    let [x, y, z] = SIZE.map(VarInt);
    let data = TestInstanceData {
        test: Some(Identifier::new(TEST).unwrap()),
        size: Vec3i { x, y, z },
        rotation: Rotation::None,
        ignore_entities: true,
        status: TestInstanceStatus::Cleared,
        error_message: None,
    };
    client.test_instance_action(AT, action, data).await.unwrap();
    seen(client, 1200).await;
}

#[tokio::test]
async fn a_structure_keeps_its_entities_and_a_reset_clears_the_box() {
    let (instance, mut ann, folder) = placed("test-entities", |f| pack(f, "saved", None)).await;
    summon(&instance, &mut ann, 2).await;
    let got = press(&mut ann, TestInstanceAction::Save, TEST, SIZE).await;
    assert_eq!(got, []);
    let file = folder.join("generated/acme/structure/saved.nbt");
    let saved = read_structure(&file).unwrap();
    assert_eq!(saved.entities.len(), 3, "{:?}", saved.entities);

    // What a run left in the box goes, and the entities of the structure are new ones.
    instance.command("summon cow 4.5 64 6.5");
    prime(&mut ann, 10).await;
    let old = uuids(&ann);
    assert_eq!(old.len(), 4, "{old:?}");
    assert_eq!(shown(&ann, "tnt").len(), 1);
    press(&mut ann, TestInstanceAction::Reset, TEST, SIZE).await;
    for kind in KINDS {
        let new = shown(&ann, kind);
        assert_eq!(new.len(), 1, "{kind}: {new:?}");
        assert!(!old.contains(&new[0].uuid), "{kind}: {new:?}");
    }
    assert_eq!(shown(&ann, "tnt").len(), 0);

    // With entities ignored the box is cleared and nothing is placed.
    press_ignoring(&mut ann, TestInstanceAction::Reset).await;
    assert_eq!(uuids(&ann), BTreeSet::new());
    summon(&instance, &mut ann, 20).await;
    press_ignoring(&mut ann, TestInstanceAction::Save).await;
    assert_eq!(read_structure(&file).unwrap().entities.len(), 0);

    // A clear takes them away too.
    assert_eq!(uuids(&ann).len(), 3);
    instance.command("test clearall");
    seen(&mut ann, 600).await;
    assert_eq!(uuids(&ann), BTreeSet::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn export_saves_the_structure_and_says_that_exporting_is_disabled() {
    let (instance, mut ann, folder) = placed("test-export", |f| pack(f, "saved", None)).await;
    let got = press(&mut ann, TestInstanceAction::Export, TEST, SIZE).await;
    assert_eq!(got, [message("[red]Test structure exporting is disabled")]);
    let file = folder.join("generated/acme/structure/saved.nbt");
    assert_eq!(read_structure(&file).unwrap().size, SIZE);

    // A save that fails says only why.
    let got = press(&mut ann, TestInstanceAction::Export, TEST, [49, 1, 1]).await;
    let why = "test_instance_block.error.unable_to_save(1,63,2)";
    assert_eq!(got, [message(why)]);
    instance.shutdown().await;
}
