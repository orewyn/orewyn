//! Running a command line from a plugin (`host:commands/run`), as vanilla's `execute` does.

#[cfg(orewyn_worlds)]
use crate::ctx::Ctx;
#[cfg(orewyn_worlds)]
use crate::error::Error;
#[cfg(orewyn_worlds)]
use crate::events::{CommandHeard, CommandSource};

/// Who the host says sent the answer of a command that a plugin ran.
pub(crate) const SENDER: &str = "host:commands/run";

/// The answer of a command line that a plugin ran with a tag, for `#[orewyn::command_ran]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ran {
    /// The number that the plugin gave the line.
    pub tag: u32,
    /// What the command gave: 0 when it failed.
    pub result: i32,
    /// The waiting command that the line was part of; `ctx.command_result` sets its result.
    pub console: Option<u32>,
}

impl Ran {
    /// Whether the command ran and did not fail.
    #[must_use]
    pub fn success(&self) -> bool {
        self.result != 0
    }

    /// Reads the bytes of the host's message.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let (&[tag, result, console], []) = payload.as_chunks::<4>() else {
            return None;
        };
        let console = u32::from_le_bytes(console);
        Some(Self {
            tag: u32::from_le_bytes(tag),
            result: i32::from_le_bytes(result),
            console: (console != 0).then_some(console),
        })
    }
}

#[cfg(orewyn_worlds)]
impl Ctx {
    /// Runs `line` as `source` says, after this call and before anything else goes on.
    /// With a `tag` other than 0, `#[orewyn::command_ran]` gets its result. Needs
    /// `host:commands/run`; the level is at most 2.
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
    pub(super) fn run_line(
        &mut self,
        source: &CommandSource,
        line: &str,
        console: u32,
        tag: u32,
    ) -> Result<(), Error> {
        let uuid = |e: &Option<crate::cmd::Entity>| {
            e.as_ref().map_or_else(Default::default, |e| e.uuid.clone())
        };
        let [x, y, z] = source.position;
        let [yaw, pitch] = source.rotation.map(f64::from);
        let mut place = alloc::vec::Vec::with_capacity(40);
        for value in [x, y, z, yaw, pitch] {
            place.extend(value.to_le_bytes());
        }
        let heard = match source.heard {
            CommandHeard::All => 0,
            CommandHeard::NoFailures => 1,
            CommandHeard::Nothing => 2,
        };
        Ok(crate::world::host::commands::run::run(
            line,
            &uuid(&source.sender),
            &uuid(&source.executor),
            &source.world,
            &place,
            source.level,
            heard,
            console,
            tag,
        )?)
    }
}
