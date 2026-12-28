//! The counters of the blocks that a player opens.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The counter of using a block, by the block's name without its namespace.
fn counter(block: &str) -> Option<&'static str> {
    if block.ends_with("shulker_box") {
        return Some("minecraft:open_shulker_box");
    }
    Some(match block {
        "chest" => "minecraft:open_chest",
        // Every copper chest, whatever its age and wax.
        b if b.ends_with("copper_chest") => "minecraft:open_chest",
        "trapped_chest" => "minecraft:trigger_trapped_chest",
        "ender_chest" => "minecraft:open_enderchest",
        "barrel" => "minecraft:open_barrel",
        "crafting_table" => "minecraft:interact_with_crafting_table",
        "furnace" => "minecraft:interact_with_furnace",
        "blast_furnace" => "minecraft:interact_with_blast_furnace",
        "smoker" => "minecraft:interact_with_smoker",
        "campfire" | "soul_campfire" => "minecraft:interact_with_campfire",
        "hopper" => "minecraft:inspect_hopper",
        "dispenser" => "minecraft:inspect_dispenser",
        "dropper" => "minecraft:inspect_dropper",
        "brewing_stand" => "minecraft:interact_with_brewingstand",
        "beacon" => "minecraft:interact_with_beacon",
        "anvil" | "chipped_anvil" | "damaged_anvil" => "minecraft:interact_with_anvil",
        "grindstone" => "minecraft:interact_with_grindstone",
        "smithing_table" => "minecraft:interact_with_smithing_table",
        "loom" => "minecraft:interact_with_loom",
        "cartography_table" => "minecraft:interact_with_cartography_table",
        "stonecutter" => "minecraft:interact_with_stonecutter",
        "lectern" => "minecraft:interact_with_lectern",
        _ => return None,
    })
}

impl State {
    pub(crate) fn count_use_of_block(&mut self, player: EntityId, pos: [i32; 3]) {
        let block = self.block_name_at(player, pos);
        let block = block.as_deref().and_then(|n| n.strip_prefix("minecraft:"));
        if let Some(key) = block.and_then(counter) {
            self.custom(player, key, 1);
        }
    }
}
