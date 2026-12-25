//! What the screen of a structure block sends and says.

use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{
    Mirror, Rotation, StructureBlockFlags, StructureMode, StructureUpdateType,
};
use orewyn::tools::testclient::protocol::{BoundedString, Position, VarLong};
use orewyn::tools::testclient::{Seen, TestClient};

use super::AT;
use crate::common::worlds::{message, seen};

/// A screen that loads `name` one block above the structure block, unchanged.
pub(crate) fn screen(mode: StructureMode, name: &str, size: [i8; 3]) -> SetStructureBlock {
    let [x, y, z] = AT;
    SetStructureBlock {
        pos: Position::new(x, y, z).unwrap(),
        update_type: StructureUpdateType::UpdateData,
        mode,
        name: BoundedString::new(name.to_owned()).unwrap(),
        offset_x: 0,
        offset_y: 2,
        offset_z: 0,
        size_x: size[0],
        size_y: size[1],
        size_z: size[2],
        mirror: Mirror::None,
        rotation: Rotation::None,
        data: BoundedString::new(String::new()).unwrap(),
        integrity: 1.0,
        seed: VarLong(0),
        flags: StructureBlockFlags {
            ignore_entities: true,
            show_air: false,
            show_bounding_box: true,
            strict: false,
        },
    }
}

pub(crate) async fn press(
    client: &mut TestClient,
    update_type: StructureUpdateType,
    screen: &SetStructureBlock,
) -> Vec<Seen> {
    let screen = SetStructureBlock {
        update_type,
        ..screen.clone()
    };
    client.set_structure_block(&screen).await.unwrap();
    seen(client, 800).await
}

pub(super) fn said(key: &str, name: &str) -> Vec<Seen> {
    vec![message(&format!("structure_block.{key}({name})"))]
}
