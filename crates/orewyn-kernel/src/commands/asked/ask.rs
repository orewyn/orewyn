//! What a plugin asks of `host:commands/run`.

use uuid::Uuid;

use crate::kernel::commands::Heard;

/// What a plugin asks of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskKind {
    /// Run it as a command.
    Line,
    /// Resolve its words for the source (`resolve`).
    Resolve,
    /// Say which commands the source may run (`list`). There is no line.
    List,
    /// It is a function or tag and its arguments: run it as the built-in `function` does.
    Function,
    /// End the function that runs the plugin's command with what the line gives.
    ReturnRun,
    /// End it with this value. There is no line.
    Return(i32),
}

/// A line that a plugin asks to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// Who asks.
    pub plugin: String,
    /// The command, with or without `/`.
    pub line: String,
    /// The player who hears it.
    pub sender: Option<Uuid>,
    /// What `@s` means.
    pub executor: Option<Uuid>,
    /// The world it runs in.
    pub world: String,
    /// `[x, y, z]`.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether `^` and `facing` count from the eyes of the executor.
    pub eyes: bool,
    /// The operator level asked for.
    pub level: u8,
    /// The origin of the source, as the instance issued it, or 0.
    pub origin: u32,
    /// Who hears what it says.
    pub heard: Heard,
    /// The waiting command that this is part of, or 0.
    pub console: u32,
    /// The number of the answer; 0 asks for none.
    pub tag: u32,
    /// What to do with `line`.
    pub kind: AskKind,
}
