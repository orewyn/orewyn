//! An eye of ender that flies and the loot of a table, which the plugin tells of together.

use orewyn::prelude::*;

/// Earned by an eye of ender that flies at least 100 blocks on the ground, and by the loot
/// of the desert well.
pub(crate) const ADVANCEMENTS: [(&str, &str); 2] = [
    (
        "test:eye",
        r#"{"criteria":{"far":{"trigger":"minecraft:used_ender_eye",
    "conditions":{"distance":{"min":100}}}}}"#,
    ),
    (
        "test:loot",
        r#"{"criteria":{"well":{"trigger":"minecraft:player_generates_container_loot",
    "conditions":{"loot_tables":"minecraft:archaeology/desert_well"}}}}"#,
    ),
];

/// Tells of the loot of the table `archaeology/<table>` and of an eye that flies to `target`.
pub(crate) fn tell(
    ctx: &mut Ctx,
    player: PlayerHandle,
    table: &str,
    target: BlockPos,
) -> Result<(), Error> {
    ctx.raise_player_generates_container_loot(player, &alloc::format!("archaeology/{table}"))?;
    ctx.raise_used_ender_eye(player, target)
}
