//! The test plugin of claimed loot: a chest or chest minecart with the dungeon table gets the igloo table with
//! its own seed, one with the pyramid table stays unfilled, and `/fillchest` fills the chest
//! at 2, 62, 0 from the igloo table.
#![no_std]

use orewyn::blocks::{ContainerFill, Level};
use orewyn::loot::ContainerLoot;
use orewyn::prelude::*;

const IGLOO: &str = "minecraft:chests/igloo_chest";

#[orewyn::plugin(id = "test:loot-fill")]
#[derive(Default)]
struct LootFill;

#[orewyn::handlers(id = "test:loot-fill")]
impl LootFill {
    #[orewyn::fill_loot]
    fn fill_loot(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        fill: &ContainerFill,
    ) -> Option<ContainerLoot> {
        let asked = &fill.asked;
        (asked.table != "minecraft:chests/desert_pyramid").then(|| ContainerLoot {
            // A map chest keeps its table, so that its map shows.
            table: if asked.table.ends_with("_map") {
                asked.table.clone()
            } else {
                IGLOO.into()
            },
            ..asked.clone()
        })
    }

    #[orewyn::command("fillchest", needs_player)]
    fn fill_chest(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<Text, Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let loot = ContainerLoot {
            table: IGLOO.into(),
            seed: 42,
            luck: 0.0,
        };
        let at = BlockPos { x: 2, y: 62, z: 0 };
        ctx.fill_loot(world, at, Some(&loot), Some(player))?;
        Ok(text!("filled"))
    }
}
