//! The rows that `host:entities/read.leashes` answers.

use orewyn_shared::world::{LeashEndRow, LeashRow, db};

use crate::kernel::{SeenLeash, SeenLeashEnd};

pub(super) fn encode(found: Vec<SeenLeash>) -> Vec<u8> {
    let end = |seen: SeenLeashEnd| LeashEndRow {
        uuid: seen.uuid,
        kind: seen.kind.to_owned(),
        position: seen.position.into(),
        velocity: seen.velocity.into(),
        yaw: seen.yaw,
        width: seen.width,
        height: seen.height,
    };
    let row = |seen: SeenLeash| LeashRow {
        held: end(seen.held),
        holder: end(seen.holder),
    };
    db::encode(&found.into_iter().map(row).collect::<Vec<_>>())
}
