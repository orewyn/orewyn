//! Test blocks and test instance blocks, as their screens and block entities hold them.

use std::sync::Arc;

use orewyn_shared::world::behaviour::StructureRotation;
use orewyn_shared::world::game_rules::{GameRule, RuleValue};

use super::Difficulty;

/// What a test block does, vanilla's `TestBlockMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TestBlockMode {
    /// The start of a test.
    #[default]
    Start,
    /// Logs its message.
    Log,
    /// Fails the test.
    Fail,
    /// Passes the test.
    Accept,
}

impl TestBlockMode {
    /// The name in the block state and the block entity.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Log => "log",
            Self::Fail => "fail",
            Self::Accept => "accept",
        }
    }
}

/// The last outcome of a test instance block's test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TestProgress {
    /// Not run since it was reset.
    #[default]
    Cleared,
    /// Running.
    Running,
    /// Done.
    Finished,
}

impl TestProgress {
    /// The name in the block entity.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cleared => "cleared",
            Self::Running => "running",
            Self::Finished => "finished",
        }
    }
}

/// The settings of a test instance block: the `data` compound of its block entity.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TestInstance {
    /// The test instance, such as `minecraft:always_pass`.
    pub test: Option<String>,
    /// The size of the structure.
    pub size: [i32; 3],
    /// How it is turned.
    pub rotation: StructureRotation,
    /// Whether the structure's entities are left out.
    pub ignore_entities: bool,
    /// The last outcome.
    pub status: TestProgress,
}

/// A button of a test instance block's screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TestAction {
    /// The screen opened.
    Init,
    /// Another test was typed.
    Query,
    /// Done.
    Set,
    /// Reset and load.
    Reset,
    /// Save the structure.
    Save,
    /// Export the structure.
    Export,
    /// Load and run.
    Run,
}

/// What the screen says of a test of a built-in function.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TestDescription {
    /// The function it runs; `None` for a block based test.
    pub function: Option<String>,
    /// The structure it runs in.
    pub structure: String,
    /// The environment it runs in.
    pub environment: String,
}

/// One block of a test's structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureBlock {
    /// Where it sits, from the structure's corner.
    pub pos: [i32; 3],
    /// The block's name, shared by the blocks of one state.
    pub name: Arc<str>,
    /// Its state properties, shared as the name is: a file names a state once for thousands of
    /// blocks.
    pub properties: Arc<[(String, String)]>,
    /// Its block entity, if it has one.
    pub nbt: Option<Vec<u8>>,
}

/// A structure that a test runs in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Structure {
    /// Width, height and depth.
    pub size: [i32; 3],
    /// Its blocks; a position that is not here is air.
    pub blocks: Vec<StructureBlock>,
    /// Its entities.
    pub entities: Vec<StructureEntity>,
}

/// One entity of a structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureEntity {
    /// The block it is in, from the structure's corner.
    pub block: [i32; 3],
    /// The entity as network NBT, with `Pos` from the corner.
    pub nbt: Vec<u8>,
}

/// The longest side of a structure, as vanilla's structure blocks have it.
pub const MAX_STRUCTURE_SIDE: i32 = 48;

/// The weather that a test environment asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestWeather {
    /// No rain.
    Clear,
    /// Rain without thunder.
    Rain,
    /// Rain and thunder.
    Thunder,
}

/// One thing that the environment of a test sets while the test runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestCondition {
    /// A game rule with a value that fits it.
    Rule(GameRule, RuleValue),
    /// The ticks of the overworld clock.
    Time(u64),
    /// The weather.
    Weather(TestWeather),
    /// The difficulty.
    Difficulty(Difficulty),
    /// Data pack functions that run when the run starts and when it ends.
    Functions {
        /// The one that runs at the start.
        setup: Option<String>,
        /// The one that runs at the end.
        teardown: Option<String>,
    },
    /// Vanilla's `day` timeline, on top of the timelines of the dimension.
    DayTimeline,
}

/// A test instance: what `data/<namespace>/test_instance/<path>.json` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestDefinition {
    /// Its ID.
    pub id: String,
    /// The function of a function test; `None` for a block based test.
    pub function: Option<String>,
    /// The environment it names.
    pub environment: String,
    /// What that environment sets, in order.
    pub conditions: Vec<TestCondition>,
    /// The ID of its structure.
    pub structure_id: String,
    /// The structure, if it was found.
    pub structure: Option<Structure>,
    /// How the structure is turned where it stands.
    pub rotation: StructureRotation,
    /// The ticks before the test starts.
    pub setup_ticks: i32,
    /// The ticks that it may take.
    pub max_ticks: i32,
    /// Whether a failure counts.
    pub required: bool,
    /// Whether the test sees the sky, without barriers around it.
    pub sky_access: bool,
}

impl TestDefinition {
    /// The size of its structure where it stands.
    #[must_use]
    pub fn world_size(&self) -> Option<[i32; 3]> {
        self.structure.as_ref().map(|s| self.rotation.size(s.size))
    }
}

/// The test instances of the data packs, and where structures are saved. It reads the other
/// files of the packs too.
pub trait GameTests: orewyn_shared::world::behaviour::DataPacks {
    /// The test instance `id`.
    fn find(&self, id: &str) -> Option<TestDefinition>;

    /// The structure `id`, saved or of a data pack.
    fn structure(&self, id: &str) -> Option<Structure>;

    /// The bytes of the structure file that a structure block saved as `id`, or why they
    /// cannot be read. `None` where no block saved it.
    fn saved_file(&self, id: &str) -> Option<Result<Vec<u8>, String>>;

    /// Saves the structure `id`. False where it cannot be saved.
    fn save(&self, id: &str, structure: &Structure) -> bool;

    /// Holds `id` until the instance stops, with no file, as vanilla does for a redstone save.
    fn keep(&self, id: &str, structure: Structure);

    /// Drops what [`Self::keep`] holds for `id`.
    fn forget(&self, id: &str);

    /// From now on [`Self::save`] writes no file, and holds what a replay saves for its reads.
    fn detach(&self);
}

/// Writes and reads the block entities of test blocks and test instance blocks.
pub trait TestFormat {
    /// The block entity of a test block.
    fn test_block(&self, mode: TestBlockMode, message: &str, powered: bool) -> Vec<u8>;

    /// The block entity of a test instance block.
    fn test_instance(&self, data: &TestInstance) -> Vec<u8>;

    /// The message of the block entity `nbt` of a test block.
    fn read_test_message(&self, nbt: &[u8]) -> String;

    /// The settings that the block entity `nbt` of a test instance block holds.
    fn read_test_instance(&self, nbt: &[u8]) -> TestInstance;
}
