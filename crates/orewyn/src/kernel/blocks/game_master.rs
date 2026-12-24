//! Vanilla's game master blocks: only a creative player of operator level 2 or more places or
//! breaks them (`Player.canUseGameMasterBlocks`). Plugins write them as they like.

use crate::model::GameMode;
use orewyn_shared::world::behaviour::BlockView;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The blocks whose class is a `GameMasterBlock` in 26.4.1.
const BLOCKS: [&str; 7] = [
    "minecraft:command_block",
    "minecraft:chain_command_block",
    "minecraft:repeating_command_block",
    "minecraft:structure_block",
    "minecraft:jigsaw",
    "minecraft:test_block",
    "minecraft:test_instance_block",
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
        if found && !(self.game_mode(player) == GameMode::Creative && self.level_of(player) >= 2) {
            return Err("only an operator in creative mode uses this block".to_owned());
        }
        Ok(())
    }
}
