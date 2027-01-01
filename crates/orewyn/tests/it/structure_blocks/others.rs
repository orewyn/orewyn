//! The entities of a box that are no stand, frame or painting.

use std::collections::BTreeSet;

use orewyn::storage::anvil::read_structure;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, StructureMode, StructureUpdateType,
};
use orewyn::tools::testclient::{ShownEntity, TestClient};

use super::{file, placed, press, screen};
use crate::common::building::{item, place};
use crate::common::scene;
use crate::common::worlds::{entity_kind, seen};

/// The shown entities of a type that `old` did not have.
fn new_ones(client: &TestClient, old: &BTreeSet<uuid::Uuid>, kind: &str) -> Vec<ShownEntity> {
    let kind = entity_kind(kind);
    let new = client.entities().filter(|e| !old.contains(&e.uuid));
    new.filter(|e| e.kind == kind).cloned().collect()
}

#[tokio::test]
async fn a_load_places_every_entity_that_the_box_met() {
    let (instance, mut ann, folder) = placed("structure-others").await;
    place(&mut ann, "rail", [3, 62, 2], 2).await;
    ann.set_creative_slot(36, item("minecart")).await.unwrap();
    ann.use_item_on([3, 63, 2], BlockFace::Up, 3).await.unwrap();
    scene::summon(&instance, "cow", [3.5, 63.0, 4.5], "");
    // A stand is half a block wide: the first meets the box from outside, not the second.
    scene::summon(&instance, "armor_stand", [6.2, 63.0, 1.5], "");
    scene::summon(&instance, "armor_stand", [6.5, 63.0, 4.5], "");
    place(&mut ann, "tnt", [4, 62, 4], 4).await;
    seen(&mut ann, 300).await;
    place(&mut ann, "redstone_block", [5, 62, 4], 5).await;
    ann.set_creative_stack(-1, item("diamond"), 3, Vec::new())
        .await
        .unwrap();

    // From [0, 63, 0] to [6, 66, 6].
    let mut save = SetStructureBlock {
        offset_x: -1,
        offset_y: 0,
        offset_z: -2,
        ..screen(StructureMode::Save, "acme:all", [6, 3, 6])
    };
    save.flags.ignore_entities = false;
    press(&mut ann, StructureUpdateType::SaveArea, &save).await;
    let saved = read_structure(&file(&folder, "all")).unwrap();
    assert_eq!(saved.entities.len(), 5, "{:?}", saved.entities);

    let old: BTreeSet<_> = ann.entities().map(|e| e.uuid).collect();
    let load = SetStructureBlock {
        mode: StructureMode::Load,
        offset_x: 10,
        ..save
    };
    press(&mut ann, StructureUpdateType::LoadArea, &load).await;
    for kind in ["minecart", "cow", "armor_stand", "tnt", "item"] {
        let new = new_ones(&ann, &old, kind);
        assert_eq!(new.len(), 1, "{kind}: {new:?}");
        assert!(new[0].position.0 > 10.0, "{kind}: {new:?}");
    }
    let new = new_ones(&ann, &old, "armor_stand");
    // The client learns of a move in steps of 1/4096.
    let (x, y, z) = new[0].position;
    assert!((x - 17.2).abs() < 0.001, "{x}");
    assert_eq!((y, z), (63.0, 1.5));
    instance.shutdown().await;
}
