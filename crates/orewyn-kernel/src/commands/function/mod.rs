//! `function` and `return`, with vanilla's messages
//! ([ADR-0515](../../../../../docs/adr/ADR-0515-functions-run-from-a-stack.md)).

mod apart;
mod library;
mod returns;
mod run;
mod runner;
mod tags;

pub(crate) use run::{FunctionState, Then};
pub(crate) use runner::Item;

use crate::model::command::Invocation;
use crate::model::function::Arguments;

use super::Source;
use crate::kernel::tick::State;

pub(super) fn function(st: &mut State, by: &Source, i: &Invocation) {
    st.call_typed(by, i.arg("name"), i.arg("arguments"));
}

impl State {
    /// Runs the function or tag `name` with the macro arguments `text`, and tells `by` why
    /// not. `false` when it did not run.
    fn call_typed(&mut self, by: &Source, name: &str, text: &str) -> bool {
        let arguments = match Some(text).filter(|a| !a.is_empty()).map(Arguments::parse) {
            Some(Ok(arguments)) => Some(arguments),
            Some(Err(why)) => {
                self.reply(by, &why);
                return false;
            }
            None => None,
        };
        let mut ran = true;
        self.function_scope(by, |st| {
            if let Err(why) = st.call_function(by, name, arguments.as_ref(), None) {
                st.reply(by, &why);
                ran = false;
            }
        });
        ran
    }

    /// [`Self::call_typed`] of a line that a plugin asked for: the ID, a space and the
    /// arguments.
    pub(super) fn run_function(&mut self, by: &Source, line: &str) -> bool {
        let (name, arguments) = line.split_once(' ').unwrap_or((line, ""));
        self.call_typed(by, name, arguments)
    }
}

/// `return <value>`, `return fail` and `return run <command>`: ends the function that runs
/// it. Outside a function it does nothing but run the command, as in vanilla.
pub(super) fn return_(st: &mut State, by: &Source, i: &Invocation) {
    let Some(command) = i.args.get("command") else {
        // `fail` has no value, and answers 0.
        return st.return_from(i.arg("value").parse().unwrap_or(0));
    };
    let mut command = command.trim_start_matches('/');
    // `return run return run` is one return, however often it is written.
    while let Some(rest) = command.strip_prefix("return run ") {
        command = rest.trim_start_matches('/');
    }
    st.return_run(by, command);
}
