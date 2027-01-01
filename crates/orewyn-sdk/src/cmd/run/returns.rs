//! Ending the function that runs a plugin's command, as `return` does.

use super::{place, uuids};
use crate::cmd::Command;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::CommandSource;

impl Ctx {
    /// Ends the function that runs the plugin's command with `value`, as `return <value>`
    /// does. `return fail` is 0. Outside a function nothing happens.
    ///
    /// # Errors
    ///
    /// The permission is missing.
    pub fn end_function(&mut self, value: i32) -> Result<(), Error> {
        Ok(crate::world::host::commands::run::return_value(value)?)
    }
}

impl Command<'_> {
    /// Runs `line` and ends the function that runs this command, with the result of the
    /// line, as `return run <line>` does. Outside a function it runs the line.
    ///
    /// # Errors
    ///
    /// As [`Ctx::run_command`].
    pub fn return_run(
        &self,
        _ctx: &mut Ctx,
        source: &CommandSource,
        line: &str,
    ) -> Result<(), Error> {
        let [sender, executor] = uuids(source);
        let place = place(source);
        Ok(crate::world::host::commands::run::return_run(
            line,
            &sender,
            &executor,
            &source.world,
            &place,
            source.level,
            source.origin.0,
            source.heard as u8,
            self.console.unwrap_or(0),
        )?)
    }
}
