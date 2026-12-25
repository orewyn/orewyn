//! Structure blocks: an operator saves, loads and measures structures with them, as
//! vanilla's `StructureBlockEntity` does
//! ([ADR i1029](../../../../../docs/adr/i1029-structure-blocks.md)).
//!
//! `ponytail:` a redstone signal does not press the buttons, and structures keep no
//! entities. Upgrade path: the neighbour updates of the block, and the entity codec.

use orewyn_shared::world::StateInfo;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::testing::translated;
use crate::kernel::tick::State;
use crate::model::item::ContainerFormat;
use crate::model::{
    ClientAction, StructureButton, StructureMode, StructureSettings, StructureSubmit, structure_id,
};

mod detect;
mod jigsaw;
mod load;
mod save;
mod stamp;

pub(crate) use stamp::Stamp;

const BLOCK: &str = "minecraft:structure_block";

/// The block entity that a structure block has when it is set: its mode is the state's.
pub(crate) fn born(format: &dyn ContainerFormat, state: &StateInfo) -> Vec<u8> {
    let mode = state.pairs().find(|p| p.0 == "mode").map(|p| p.1);
    let settings = StructureSettings {
        mode: StructureMode::ALL
            .into_iter()
            .find(|m| Some(m.name()) == mode)
            .unwrap_or_default(),
        ..StructureSettings::default()
    };
    format.structure_block(&settings)
}

impl State {
    /// Takes what a structure block's screen sends. Returns whether the action was that.
    pub(crate) fn structure_block_action(
        &mut self,
        player: EntityId,
        action: &ClientAction,
    ) -> bool {
        let ClientAction::SetStructureBlock(sent) = action else {
            return false;
        };
        if let Some(world) = self.game_master_editor(player, sent.pos, BLOCK) {
            self.press_structure_block(player, &world, sent);
        }
        true
    }

    fn press_structure_block(&mut self, player: EntityId, world: &str, sent: &StructureSubmit) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let nbt = self
            .chunks
            .get(world)
            .and_then(|c| c.block_entity(sent.pos));
        let old = format.read_structure_block(nbt.unwrap_or_default());
        let id = structure_id(&sent.settings.name);
        let author = if old.author.is_empty() {
            self.player_name(player)
        } else {
            old.author
        };
        let settings = StructureSettings {
            name: id.clone().unwrap_or_default(),
            author,
            powered: old.powered,
            ..sent.settings.clone()
        };
        self.write_structure_block(world, sent.pos, &settings);
        if sent.button == StructureButton::Done {
            return;
        }
        let Some(name) = id else {
            let key = "structure_block.invalid_structure_name";
            let typed = sent.settings.name.clone();
            self.send_command(player, translated(key, vec![typed]));
            return;
        };
        let key = match sent.button {
            StructureButton::Done => return,
            StructureButton::Save => self.save_structure(world, sent.pos, &settings),
            StructureButton::Load => self.load_structure(world, sent.pos, &settings),
            StructureButton::Detect => self.detect_size(world, sent.pos, &settings),
        };
        self.send_command(player, translated(key, vec![name]));
    }

    /// Writes the block's state and block entity.
    fn write_structure_block(&mut self, world: &str, pos: Pos, settings: &StructureSettings) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        let mode = [("mode", settings.mode.name())];
        let Some(state) = registry.and_then(|r| r.state_id_or_default(BLOCK, &mode)) else {
            return;
        };
        self.write_blocks(world, &[(pos, state)], true);
        self.write_block_entities(world, vec![(pos, format.structure_block(settings))]);
    }
}
