//! Test blocks and test instance blocks, as vanilla's screens edit them and its game test
//! framework runs a test.
//!
//! A test instance is a block based test of a data pack, or `minecraft:always_pass`, the one
//! function test that is built in. Its environment holds while it runs.
//! `ponytail:` a structure is placed without its entities.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ContainerFormat;
use crate::model::{
    ClientAction, GameMode, Structure, TestBlockMode, TestDefinition, TestDescription,
    TestInstance, TestRotation,
};

mod buttons;
mod environment;
mod find;
mod place;
mod run;
mod save;
mod start;

pub(crate) use run::TestRun;

const ALWAYS_PASS: &str = "minecraft:always_pass";

/// What a test block takes and gives while a test runs.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TestSignal {
    /// A start block that triggered, which gives a signal.
    pub(crate) source: bool,
    /// Whether a signal reached it at the last look.
    pub(crate) input: bool,
    /// Whether it triggered and the test has not seen it.
    pub(crate) triggered: bool,
}

fn always_pass() -> TestDefinition {
    TestDefinition {
        id: ALWAYS_PASS.to_owned(),
        function: Some(ALWAYS_PASS.to_owned()),
        environment: "minecraft:default".to_owned(),
        conditions: Vec::new(),
        structure_id: "minecraft:empty".to_owned(),
        structure: Some(Structure {
            size: [1, 1, 1],
            blocks: Vec::new(),
        }),
        setup_ticks: 1,
        max_ticks: 1,
        required: false,
        rotation: TestRotation::None,
        sky_access: false,
    }
}

/// The block entity that a test block or test instance block named `name` has when it is set.
pub(crate) fn born(
    format: &dyn ContainerFormat,
    name: &str,
    state: &orewyn_shared::world::StateInfo,
) -> Option<Vec<u8>> {
    match name {
        "minecraft:test_instance_block" => Some(format.test_instance(&TestInstance::default())),
        "minecraft:test_block" => Some(format.test_block(mode_of(state)?, "", false)),
        _ => None,
    }
}

/// The mode of a test block's state.
fn mode_of(state: &orewyn_shared::world::StateInfo) -> Option<TestBlockMode> {
    let mode = state.pairs().find(|p| p.0 == "mode").map(|p| p.1);
    [
        TestBlockMode::Start,
        TestBlockMode::Log,
        TestBlockMode::Fail,
        TestBlockMode::Accept,
    ]
    .into_iter()
    .find(|m| Some(m.name()) == mode)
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

    pub(crate) fn test_format(&self, world: &str) -> Option<std::sync::Arc<dyn ContainerFormat>> {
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
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.live.test_blocks.remove(&pos);
        }
        self.write_blocks(world, &[(pos, state)], true);
        let nbt = format.test_block(mode, message, false);
        self.write_block_entities(world, vec![(pos, nbt)]);
    }

    /// The test instance named `test`.
    pub(crate) fn test_definition(&self, test: Option<&str>) -> Option<TestDefinition> {
        let id = test?;
        if id == ALWAYS_PASS {
            return Some(always_pass());
        }
        self.player_settings.tests.as_ref()?.find(id)
    }

    /// The test of `data` with its structure turned as the test and then the block say,
    /// which is how it stands in the world.
    pub(crate) fn turned_test(&self, data: &TestInstance) -> Option<TestDefinition> {
        let mut test = self.test_definition(data.test.as_deref())?;
        test.rotation = test.rotation.then(data.rotation);
        if let (Some(structure), Some(store)) = (&test.structure, &self.player_settings.tests) {
            test.structure = Some(store.turn(structure, test.rotation));
        }
        Some(test)
    }

    fn describe_test(test: &TestDefinition) -> TestDescription {
        TestDescription {
            function: test.function.clone(),
            structure: test.structure_id.clone(),
            environment: test.environment.clone(),
        }
    }
}
