//! Running a command line from a plugin (`host:commands/run`), as vanilla's `execute` does.

#[cfg(orewyn_worlds)]
use crate::ctx::Ctx;
#[cfg(orewyn_worlds)]
use crate::error::Error;
#[cfg(orewyn_worlds)]
use crate::events::CommandSource;

/// The answer of a command line that a plugin ran with a tag, for `#[orewyn::command_ran]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// The number that the plugin gave the line.
    pub tag: u32,
    /// What the command gave: 0 when it failed. For a line that calls functions it is the
    /// sum of what they return.
    pub result: i32,
    /// The waiting command that the line was part of. `ctx.command_result` sets its result.
    pub console: Option<u32>,
    /// The last thing that the command told its source, as plain text, even where the source
    /// hears nothing. It is empty when the command said nothing, and what a command block
    /// keeps as its last output.
    pub output: alloc::string::String,
}

impl Ran {
    /// Whether the command ran and did not fail.
    #[must_use]
    pub fn success(&self) -> bool {
        self.result != 0
    }

    /// Reads the bytes of the host's message.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let (words, output) = payload.split_first_chunk::<12>()?;
        let (&[tag, result, console], []) = words.as_chunks::<4>() else {
            return None;
        };
        let console = u32::from_le_bytes(console);
        Some(Self {
            tag: u32::from_le_bytes(tag),
            result: i32::from_le_bytes(result),
            console: (console != 0).then_some(console),
            output: alloc::string::String::from_utf8_lossy(output).into_owned(),
        })
    }
}

#[cfg(orewyn_worlds)]
impl Ctx {
    /// Runs `line` as `source` says, after this call and before anything else goes on.
    /// With a `tag` other than 0, `#[orewyn::command_ran]` gets its result. Needs
    /// `host:commands/run`. The level is at most 2. It can be more for a sender who has
    /// that level and typed a command of this plugin in this tick.
    ///
    /// # Errors
    ///
    /// The line is over 32 KiB, or the permission is missing.
    pub fn run_command(
        &mut self,
        source: &CommandSource,
        line: &str,
        tag: u32,
    ) -> Result<(), Error> {
        self.run_line(source, line, 0, tag)
    }

    #[allow(
        clippy::unused_self,
        reason = "a call to the host goes through the context"
    )]
    pub(crate) fn run_line(
        &mut self,
        source: &CommandSource,
        line: &str,
        console: u32,
        tag: u32,
    ) -> Result<(), Error> {
        let [sender, executor] = uuids(source);
        let place = place(source);
        Ok(crate::world::host::commands::run::run(
            line,
            &sender,
            &executor,
            &source.world,
            &place,
            source.level,
            source.heard as u8,
            console,
            tag,
        )?)
    }
}

/// The UUIDs of the sender and the executor, empty for none.
#[cfg(orewyn_worlds)]
pub(super) fn uuids(source: &CommandSource) -> [alloc::string::String; 2] {
    [&source.sender, &source.executor].map(|e| {
        e.as_ref().map_or_else(Default::default, |e| {
            alloc::string::ToString::to_string(&e.uuid)
        })
    })
}

/// `x`, `y`, `z`, yaw and pitch of the source, as the host reads them.
#[cfg(orewyn_worlds)]
pub(super) fn place(source: &CommandSource) -> alloc::vec::Vec<u8> {
    let crate::Vec3 { x, y, z } = source.position;
    let [yaw, pitch] = <[f32; 2]>::from(source.rotation).map(f64::from);
    [x, y, z, yaw, pitch]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect()
}
