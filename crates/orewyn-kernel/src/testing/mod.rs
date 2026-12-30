//! Test blocks and test instance blocks, as vanilla's screens edit them and its game test
//! framework runs a test.
//!
//! A test instance is a block based test of a data pack, or `minecraft:always_pass`, the one
//! function test that is built in. Its environment holds while it runs.

use orewyn_shared::world::behaviour::{Pos, StructureRotation};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::JigsawSettings;
use crate::model::item::ContainerFormat;
use crate::model::{
    ClientAction, GameTests, Structure, TestBlockMode, TestDefinition, TestDescription,
    TestInstance,
};

mod buttons;
mod environment;
mod find;
mod place;
mod plugins;
mod run;
mod save;
mod start;

pub(crate) use find::loaded_with;
pub use plugins::TestAsk;
pub(crate) use run::{TestRun, translated};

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
            entities: Vec::new(),
        }),
        setup_ticks: 1,
        max_ticks: 1,
        required: false,
        rotation: StructureRotation::None,
        sky_access: false,
    }
}

/// The test instance `id` of `tests`, or the built-in one.
pub(crate) fn definition_in(tests: Option<&dyn GameTests>, id: &str) -> Option<TestDefinition> {
    if id == ALWAYS_PASS {
        return Some(always_pass());
    }
    tests?.find(id)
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
        "minecraft:structure_block" => Some(crate::kernel::structure_blocks::born(format, state)),
        "minecraft:jigsaw" => Some(format.jigsaw_block(&JigsawSettings::default())),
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
                if let Some(world) = self.game_master_editor(player, *pos, "minecraft:test_block") {
                    self.set_test_block(&world, *pos, *mode, message);
                }
            }
            ClientAction::TestInstance { pos, action, data } => {
                let block = "minecraft:test_instance_block";
                if let Some(world) = self.game_master_editor(player, *pos, block) {
                    self.test_instance_action(player, &world, *pos, *action, data);
                }
            }
            _ => return false,
        }
        true
    }

    fn set_test_block(&mut self, world: &str, pos: Pos, mode: TestBlockMode, message: &str) {
        let Some(format) = self.container_format(world) else {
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
        definition_in(self.player_settings.tests.as_deref(), test?)
    }

    /// The test of the block with `data`, turned as the test and then the block say.
    pub(crate) fn turned_test(&self, data: &TestInstance) -> Option<TestDefinition> {
        let mut test = self.test_definition(data.test.as_deref())?;
        test.rotation = test.rotation.then(data.rotation);
        Some(test)
    }

    /// Sets a test instance block for `id` at `pos` and runs it.
    ///
    /// # Errors
    ///
    /// What to tell who asked: no such test or structure, or the world cannot hold it.
    pub(crate) fn new_test(
        &mut self,
        world: &str,
        pos: Pos,
        id: &str,
        asker: Option<plugins::Asker>,
    ) -> Result<(), String> {
        let test = self
            .test_definition(Some(id))
            .ok_or_else(|| format!("Test {id} could not be found"))?;
        let size =
            test.structure.as_ref().map(|s| s.size).ok_or_else(|| {
                format!("Test structure {} could not be found", test.structure_id)
            })?;
        let state = self
            .chunks
            .get(world)
            .and_then(|c| c.registry())
            .and_then(|r| r.state_id_or_default("minecraft:test_instance_block", &[]))
            .ok_or("This world has no test instance block")?;
        if !self.test_fits(world, pos, test.rotation.size(size)) {
            return Err("That position is not loaded".to_owned());
        }
        let format = self
            .container_format(world)
            .ok_or("This world keeps no block entities")?;
        let data = TestInstance {
            test: Some(id.to_owned()),
            size,
            ..TestInstance::default()
        };
        self.write_blocks(world, &[(pos, state)], true);
        self.write_block_entities(world, vec![(pos, format.test_instance(&data))]);
        self.start_run(world, pos, &data, test, asker);
        Ok(())
    }

    fn describe_test(test: &TestDefinition) -> TestDescription {
        TestDescription {
            function: test.function.clone(),
            structure: test.structure_id.clone(),
            environment: test.environment.clone(),
        }
    }
}
