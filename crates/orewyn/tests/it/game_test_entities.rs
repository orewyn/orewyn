//! The entities of a test's structure, and its **Export** button.

use crate::common::scene;
use std::collections::BTreeSet;

use orewyn::instance::Instance;
use orewyn::storage::anvil::read_structure;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, Rotation, TestInstanceAction, TestInstanceData, TestInstanceStatus, Vec3i,
};
use orewyn::tools::testclient::protocol::{Identifier, VarInt};
use orewyn::tools::testclient::{ShownEntity, TestClient};
use uuid::Uuid;

use crate::block_based_tests::screen::{rest, send, through};
use crate::block_based_tests::{AT, pack, placed};
use crate::common::answers::until_client;
use crate::common::building::{item, passes, place, seen_until_ack};
use crate::common::worlds::{entity_kind, message};

const TEST: &str = "acme:saved";
const SIZE: [i32; 3] = [5, 3, 5];
const KINDS: [&str; 3] = ["cow", "armor_stand", "minecart"];

/// A mob, an armour stand and a minecart on a floor under the box, which starts at
/// [1, 64, 3]. Ann places them with a sequence from `sequence` on.
async fn summon(instance: &Instance, ann: &mut TestClient, sequence: i32) {
    scene::fill(instance, [1, 63, 3], [5, 63, 7], "stone");
    scene::summon(instance, "cow", [2.5, 64.0, 4.5], "");
    passes(ann, [3, 63, 5], "stone").await;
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
    seen_until_ack(ann, sequence + 2).await;
    until_client(ann, |c| KINDS.iter().all(|k| shown(c, k).len() == 1)).await;
}

/// Primed TNT in the box.
async fn prime(ann: &mut TestClient, sequence: i32) {
    place(ann, "tnt", [2, 63, 5], sequence).await;
    seen_until_ack(ann, sequence).await;
    place(ann, "redstone_block", [1, 63, 5], sequence + 1).await;
    seen_until_ack(ann, sequence + 1).await;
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
}

#[tokio::test]
async fn a_structure_keeps_its_entities_and_a_reset_clears_the_box() {
    let (instance, mut ann, folder) = placed("test-entities", |f| pack(f, "saved", None)).await;
    summon(&instance, &mut ann, 2).await;
    let file = folder.join("generated/acme/structure/saved.nbt");
    send(&mut ann, TestInstanceAction::Save, TEST, SIZE).await;
    until_client(&mut ann, |_| file.exists()).await;
    assert_eq!(rest(&mut ann).await, []);
    let saved = read_structure(&file).unwrap();
    assert_eq!(saved.entities.len(), 3, "{:?}", saved.entities);

    // What a run left in the box goes, and the entities of the structure are new ones.
    scene::summon(&instance, "cow", [4.5, 64.0, 6.5], "");
    prime(&mut ann, 10).await;
    until_client(&mut ann, |c| {
        uuids(c).len() == 4 && shown(c, "tnt").len() == 1
    })
    .await;
    let old = uuids(&ann);
    assert_eq!(old.len(), 4, "{old:?}");
    assert_eq!(shown(&ann, "tnt").len(), 1);
    send(&mut ann, TestInstanceAction::Reset, TEST, SIZE).await;
    let replaced = |c: &TestClient, kind: &str| matches!(shown(c, kind).as_slice(), [new] if !old.contains(&new.uuid));
    until_client(&mut ann, |c| {
        KINDS.iter().all(|k| replaced(c, k)) && shown(c, "tnt").is_empty()
    })
    .await;
    for kind in KINDS {
        let new = shown(&ann, kind);
        assert_eq!(new.len(), 1, "{kind}: {new:?}");
        assert!(!old.contains(&new[0].uuid), "{kind}: {new:?}");
    }
    assert_eq!(shown(&ann, "tnt").len(), 0);

    // With entities ignored the box is cleared and nothing is placed.
    press_ignoring(&mut ann, TestInstanceAction::Reset).await;
    until_client(&mut ann, |c| uuids(c).is_empty()).await;
    assert_eq!(uuids(&ann), BTreeSet::new());
    summon(&instance, &mut ann, 20).await;
    press_ignoring(&mut ann, TestInstanceAction::Save).await;
    let emptied = |_: &TestClient| read_structure(&file).is_ok_and(|s| s.entities.is_empty());
    until_client(&mut ann, emptied).await;
    assert_eq!(read_structure(&file).unwrap().entities.len(), 0);

    // A clear takes them away too.
    assert_eq!(uuids(&ann).len(), 3);
    instance.command("test clearall");
    until_client(&mut ann, |c| uuids(c).is_empty()).await;
    assert_eq!(uuids(&ann), BTreeSet::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn export_saves_the_structure_and_says_that_exporting_is_disabled() {
    let (instance, mut ann, folder) = placed("test-export", |f| pack(f, "saved", None)).await;
    let disabled = "[red]Test structure exporting is disabled";
    send(&mut ann, TestInstanceAction::Export, TEST, SIZE).await;
    let got = through(&mut ann, |s| *s == message(disabled)).await;
    assert_eq!(got, [message(disabled)]);
    let file = folder.join("generated/acme/structure/saved.nbt");
    assert_eq!(read_structure(&file).unwrap().size, SIZE);

    // A save that fails says only why.
    let why = "test_instance_block.error.unable_to_save(1,63,2)";
    send(&mut ann, TestInstanceAction::Export, TEST, [49, 1, 1]).await;
    let got = through(&mut ann, |s| *s == message(why)).await;
    assert_eq!(got, [message(why)]);
    instance.shutdown().await;
}
