//! Test blocks and test instance blocks, as their screens and block entities hold them.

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

/// How a structure is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TestRotation {
    /// Not turned.
    #[default]
    None,
    /// A quarter turn clockwise.
    Clockwise90,
    /// A half turn.
    Half,
    /// A quarter turn counterclockwise.
    Counterclockwise90,
}

impl TestRotation {
    /// The name in the block entity.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Clockwise90 => "clockwise_90",
            Self::Half => "180",
            Self::Counterclockwise90 => "counterclockwise_90",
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
    pub rotation: TestRotation,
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
    /// The function it runs.
    pub function: String,
    /// The structure it runs in.
    pub structure: String,
    /// The environment it runs in.
    pub environment: String,
}

/// Writes and reads the block entities of test blocks and test instance blocks.
pub trait TestFormat {
    /// The block entity of a test block.
    fn test_block(&self, mode: TestBlockMode, message: &str, powered: bool) -> Vec<u8>;

    /// The block entity of a test instance block.
    fn test_instance(&self, data: &TestInstance) -> Vec<u8>;

    /// The settings that the block entity `nbt` of a test instance block holds.
    fn read_test_instance(&self, nbt: &[u8]) -> TestInstance;
}
