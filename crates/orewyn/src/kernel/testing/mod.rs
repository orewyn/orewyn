//! Test blocks and test instance blocks, as vanilla's screens edit them and its game test
//! framework runs a test.
//!
//! `ponytail:` data packs are not loaded, so the only test instance is vanilla's own
//! `minecraft:always_pass`, a function test in an empty structure, which never reads a test
//! block. Upgrade path: test instances from data packs, with the block based runner.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ContainerFormat;
use crate::model::{ClientAction, GameMode, TestBlockMode, TestDescription, TestInstance};

mod run;

pub(crate) use run::TestRun;

/// A test instance that the instance knows.
struct Known {
    id: &'static str,
    function: &'static str,
    structure: &'static str,
    environment: &'static str,
    /// The structure's size. Each of its blocks is air.
    size: [i32; 3],
    /// The ticks before the test starts.
    setup_ticks: u8,
}

const ALWAYS_PASS: Known = Known {
    id: "minecraft:always_pass",
    function: "minecraft:always_pass",
    structure: "minecraft:empty",
    environment: "minecraft:default",
    size: [1, 1, 1],
    setup_ticks: 1,
};

fn known(test: Option<&str>) -> Option<&'static Known> {
    (test == Some(ALWAYS_PASS.id)).then_some(&ALWAYS_PASS)
}

/// The block entity that a test block or test instance block named `name` has when it is set.
pub(crate) fn born(
    format: &dyn ContainerFormat,
    name: &str,
    state: &orewyn_shared::world::StateInfo,
) -> Option<Vec<u8>> {
    match name {
        "minecraft:test_instance_block" => Some(format.test_instance(&TestInstance::default())),
        "minecraft:test_block" => {
            let mode = state.pairs().find(|p| p.0 == "mode").map(|p| p.1);
            let mode = [
                TestBlockMode::Start,
                TestBlockMode::Log,
                TestBlockMode::Fail,
                TestBlockMode::Accept,
            ]
            .into_iter()
            .find(|m| Some(m.name()) == mode)?;
            Some(format.test_block(mode, "", false))
        }
        _ => None,
    }
}

impl State {
    /// Takes what a test block's or a test instance block's screen sends. Returns whether
    /// the action was one of those.
    pub(crate) fn test_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match action {
            ClientAction::SetTestBlock { pos, mode, message } => {
                if let Some(world) = self.test_editor(player, *pos, "minecraft:test_block") {
                    self.set_test_block(&world, *pos, *mode, message);
                }
            }
            ClientAction::TestInstance { pos, action, data } => {
                if let Some(world) = self.test_editor(player, *pos, "minecraft:test_instance_block")
                {
                    self.test_instance_action(player, &world, *pos, *action, data);
                }
            }
            _ => return false,
        }
        true
    }

    /// The world of the block named `name` at `pos`, if the player is an operator in
    /// creative mode (`canUseGameMasterBlocks`).
    fn test_editor(&mut self, player: EntityId, pos: Pos, name: &str) -> Option<String> {
        let world = self.members.get(&player)?.clone();
        let may = self.game_mode(player) == GameMode::Creative && self.level_of(player) >= 2;
        (may && self.name_of_block(&world, pos) == Some(name)).then_some(world)
    }

    fn test_format(&self, world: &str) -> Option<std::sync::Arc<dyn ContainerFormat>> {
        self.chunks.get(world)?.live.items.as_ref()?.format.clone()
    }

    fn set_test_block(&mut self, world: &str, pos: Pos, mode: TestBlockMode, message: &str) {
        let Some(format) = self.test_format(world) else {
            return;
        };
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        let state = registry
            .and_then(|r| r.state_id_or_default("minecraft:test_block", &[("mode", mode.name())]));
        let Some(state) = state else {
            return;
        };
        self.write_blocks(world, &[(pos, state)], true);
        let nbt = format.test_block(mode, message, false);
        self.write_block_entities(world, vec![(pos, nbt)]);
    }

    fn describe_test(test: Option<&str>) -> Option<TestDescription> {
        known(test).map(|k| TestDescription {
            function: k.function.to_owned(),
            structure: k.structure.to_owned(),
            environment: k.environment.to_owned(),
        })
    }
}
