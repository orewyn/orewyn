//! Vanilla's game master blocks: only a creative player with `orewyn:game-master-blocks`
//! places, breaks or changes them. Plugins write them as they like.

use std::sync::Arc;

use crate::model::item::ContainerFormat;
use crate::model::{BlockDeed, GameMode};
use orewyn_shared::world::behaviour::BlockView;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::permissions::operator::GAME_MASTER_BLOCKS;

/// The blocks that only a game master may place or break, as in vanilla 26.4.1.
const BLOCKS: [&str; 7] = [
    "minecraft:command_block",
    "minecraft:chain_command_block",
    "minecraft:repeating_command_block",
    "minecraft:structure_block",
    "minecraft:jigsaw",
    "minecraft:test_block",
    "minecraft:test_instance_block",
];

/// The block entity types whose data only a game master may set, as in vanilla 26.4.1: only
/// those players apply data to them from an item.
const OP_DATA: [&str; 6] = [
    "minecraft:command_block",
    "minecraft:lectern",
    "minecraft:sign",
    "minecraft:hanging_sign",
    "minecraft:mob_spawner",
    "minecraft:trial_spawner",
];

/// Whether the block of a state is one of them.
fn is_game_master(chunks: &WorldChunks, state: u32) -> bool {
    let name = chunks.registry().and_then(|r| r.block_name(state));
    name.is_some_and(|n| BLOCKS.contains(&n))
}

impl State {
    /// Refuses a change that places `states`, or breaks the block that is at one of `broken`,
    /// when one of them is a game master block that the player may not use.
    pub(super) fn may_use_game_master(
        &mut self,
        player: EntityId,
        states: &[u32],
        broken: Option<[i32; 3]>,
    ) -> Result<(), String> {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return Ok(());
        };
        let found = states
            .iter()
            .copied()
            .chain(broken.and_then(|pos| chunks.state(pos)))
            .any(|s| is_game_master(chunks, s));
        if found && !self.is_game_master_player(player) {
            return Err("only an operator in creative mode uses this block".to_owned());
        }
        Ok(())
    }

    /// The world of the block named `name` at `pos`, if the player may use the screen of a
    /// game master block.
    pub(crate) fn game_master_editor(
        &mut self,
        player: EntityId,
        pos: [i32; 3],
        name: &str,
    ) -> Option<String> {
        let world = self.members.get(&player)?.clone();
        let may = self.is_game_master_player(player);
        (may && self.name_of_block(&world, pos) == Some(name)).then_some(world)
    }

    /// A click on a light block: a game master raises its level by one, and 15 turns to 0.
    /// Anyone else changes nothing and places nothing against it. Returns whether the block is a
    /// light.
    pub(super) fn click_light(&mut self, player: EntityId, pos: [i32; 3], hotbar: u8) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if self.name_of_block(&world, pos) != Some("minecraft:light") {
            return false;
        }
        let level = self.chunks.get(&world).and_then(|chunks| {
            let state = chunks.registry()?.state(chunks.state(pos)?)?;
            let mut pairs = state.pairs();
            pairs.find(|p| p.0 == "level")?.1.parse::<u8>().ok()
        });
        if let Some(level) = level
            && self.is_game_master_player(player)
        {
            self.set_property(&world, pos, "level", &((level + 1) % 16).to_string());
            let held = self.inventory(player).hotbar(hotbar).cloned();
            self.block_deed(player, BlockDeed::Used, pos, held.as_ref());
        }
        true
    }

    /// Whether the player is a creative player with the right to these blocks.
    pub(crate) fn is_game_master_player(&mut self, player: EntityId) -> bool {
        self.game_mode(player) == GameMode::Creative && self.player_may(player, GAME_MASTER_BLOCKS)
    }

    /// The format of the items and block entities of a world.
    pub(crate) fn container_format(&self, world: &str) -> Option<Arc<dyn ContainerFormat>> {
        self.chunks.get(world)?.live.items.as_ref()?.format.clone()
    }

    /// Whether the player may apply an item's `block_entity_data` to a block entity of a type.
    pub(crate) fn may_set_data(&mut self, player: EntityId, block_entity: &str) -> bool {
        !OP_DATA.contains(&block_entity) || self.is_game_master_player(player)
    }
}
