//! Ending the function that runs a plugin's command, as `return` does.

use super::{place, uuids};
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
    #[allow(
        clippy::unused_self,
        reason = "a call to the host goes through the context"
    )]
    pub fn end_function(&mut self, value: i32) -> Result<(), Error> {
        Ok(crate::world::host::commands::run::return_value(value)?)
    }

    #[allow(
        clippy::unused_self,
        reason = "a call to the host goes through the context"
    )]
    pub(crate) fn return_line(
        &mut self,
        source: &CommandSource,
        line: &str,
        console: u32,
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
            source.heard as u8,
            console,
        )?)
    }
}
