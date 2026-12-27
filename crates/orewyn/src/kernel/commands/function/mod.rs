//! `function` and `return`, with vanilla's messages
//! ([ADR-0515](../../../../../../docs/adr/ADR-0515-functions-run-from-a-stack.md)).

mod apart;
mod library;
mod returns;
mod run;
mod tags;

pub(crate) use run::FunctionState;

use crate::model::command::Invocation;
use crate::model::function::Arguments;

use super::Source;
use crate::kernel::tick::State;

pub(super) fn function(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("name");
    let arguments = match Some(i.arg("arguments")).filter(|a| !a.is_empty()) {
        Some(text) => match Arguments::parse(text) {
            Ok(arguments) => Some(arguments),
            Err(why) => return st.reply(by, &why),
        },
        None => None,
    };
    st.function_scope(by, |st| {
        if let Err(why) = st.call_function(by, name, arguments.as_ref(), None) {
            st.reply(by, &why);
        }
    });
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
