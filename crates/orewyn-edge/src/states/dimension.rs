//! The dimension type of a world, as the join and respawn packets name it.

use crate::model::WorldInfo;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;

/// The registry ID and the sea level of the dimension type of `world`. A world that the config
/// does not list is an overworld.
pub(super) fn dimension_type(
    ctx: &EdgeContext,
    world: &WorldInfo,
) -> Result<(i32, i32), EdgeError> {
    let name = ctx
        .settings
        .dimension_types
        .get(&world.id)
        .map_or("minecraft:overworld", String::as_str);
    let id = ctx
        .sync
        .dimension_types
        .iter()
        .position(|e| e == name)
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| EdgeError::Setup(format!("no {name} dimension type")))?;
    // ponytail: the sea level of the vanilla noise settings of the type. Upgrade path: the
    // generator states it when a plugin needs another.
    let sea_level = match name {
        "minecraft:the_nether" => 32,
        "minecraft:the_end" => 0,
        _ => 63,
    };
    Ok((id, sea_level))
}
