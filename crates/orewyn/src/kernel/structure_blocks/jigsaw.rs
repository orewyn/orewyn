//! Jigsaw blocks: an operator sets one on its screen and generates from it, as vanilla's
//! `JigsawBlockEntity` does.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView as _, DataPacks, Flags, JigsawStart, Pos, Side};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, JigsawScreen, JigsawSettings, structure_id};

const BLOCK: &str = "minecraft:jigsaw";

fn side(name: &str) -> Option<Side> {
    let names = ["down", "up", "north", "south", "west", "east"];
    let sides = [
        Side::Down,
        Side::Up,
        Side::North,
        Side::South,
        Side::West,
        Side::East,
    ];
    Some(sides[names.iter().position(|n| *n == name)?])
}

impl State {
    /// Takes what the screen of a structure block, a jigsaw block or a sign sends. Returns
    /// whether the action was that.
    pub(crate) fn building_block_action(
        &mut self,
        player: EntityId,
        action: &ClientAction,
    ) -> bool {
        let ClientAction::Jigsaw(screen) = action else {
            return self.structure_block_action(player, action) || self.sign_action(player, action);
        };
        match &**screen {
            JigsawScreen::Set { pos, settings } => {
                if let Some(world) = self.game_master_editor(player, *pos, BLOCK) {
                    self.write_jigsaw_block(&world, *pos, settings);
                }
            }
            JigsawScreen::Generate {
                pos,
                levels,
                keep_jigsaws,
            } => {
                if let Some(world) = self.game_master_editor(player, *pos, BLOCK) {
                    self.generate_jigsaw(&world, *pos, *levels, *keep_jigsaws);
                }
            }
        }
        true
    }

    fn write_jigsaw_block(&mut self, world: &str, pos: Pos, settings: &JigsawSettings) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let nbt = format.jigsaw_block(settings);
        self.write_block_entities(world, vec![(pos, nbt)]);
    }

    fn generate_jigsaw(&mut self, world: &str, pos: Pos, levels: i32, keep_jigsaws: bool) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let nbt = chunks.block_entity(pos).unwrap_or_default();
        let settings = format.read_jigsaw_block(nbt);
        // A loaded structure or a plugin may have written the pool: no ID, no file.
        let Some(pool) = structure_id(&settings.pool) else {
            return;
        };
        let front = chunks.registry().and_then(|r| {
            let state = r.state(chunks.state(pos)?)?;
            let orientation = state.pairs().find(|p| p.0 == "orientation")?.1;
            side(orientation.split_once('_')?.0)
        });
        let Some(front) = front else {
            return;
        };
        let tests = self.player_settings.tests.clone();
        let packs = tests.map(|t| -> Arc<dyn DataPacks> { t });
        let start = JigsawStart {
            at: front.from(pos),
            pool: &pool,
            target: &settings.target,
            levels,
            keep_jigsaws,
            seed: chunks.seed(),
            packs: packs.as_ref(),
        };
        let providers = &chunks.providers.blocks;
        let Some(built) = providers.iter().find_map(|p| p.jigsaw(chunks, &start)) else {
            return;
        };
        let entities = built
            .block_entities
            .iter()
            .map(|(at, data)| (*at, format.generated_block_entity(data)))
            .collect();
        // As vanilla: the blocks keep their saved shapes and hear of nothing.
        self.place_built(world, &built.blocks, entities, Flags::QUIET);
    }
}
