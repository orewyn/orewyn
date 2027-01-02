//! The spawn point that the client's compass points at.

use crate::model::WorldInfo;
use crate::protocol::generated::play::clientbound::SetDefaultSpawnPosition;
use crate::protocol::generated::types::{GlobalPos, RespawnData};
use crate::protocol::marker;

use super::{block, identifier};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::position::position;

/// Points compasses at the spawn point of `world`, in the level that the client calls
/// `level`.
pub(crate) async fn default_spawn(
    io: &mut Io<marker::Play>,
    world: &WorldInfo,
    level: &str,
) -> Result<(), EdgeError> {
    io.send(&SetDefaultSpawnPosition {
        respawn: RespawnData {
            pos: GlobalPos {
                dimension: identifier(level)?,
                // ponytail: the block of the spawn point; no terrain reads it before 0.1.0.
                pos: position([world.spawn.0, world.spawn.1, world.spawn.2].map(block))?,
            },
            yaw: world.rotation[0],
            pitch: world.rotation[1],
        },
    })
    .await
}
