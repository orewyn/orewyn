//! Runs a command and the functions that it calls before its caller goes on: `execute if
//! function`, and a line whose result a plugin asks for.

use super::run::{MAX_DEPTH, Then};
use crate::kernel::commands::Source;
use crate::kernel::tick::State;

impl State {
    /// Runs `what` and the calls that it makes now, also inside a function, whose own calls
    /// keep their place behind these. Says whether a condition's call passed. `None`, and
    /// `what` does not run, where no function runs or these nest too deep.
    fn apart(&mut self, what: impl FnOnce(&mut Self)) -> Option<bool> {
        if self.functions.depth >= MAX_DEPTH {
            return None;
        }
        let runner = self.functions.runner.as_mut()?;
        let waiting = std::mem::take(&mut runner.added);
        let outer = (runner.returned, runner.inherit.take(), runner.passed);
        let base = runner.stack.len();
        runner.passed = false;
        self.functions.depth += 1;
        what(self);
        self.drive(base);
        self.functions.depth -= 1;
        let runner = self.functions.runner.as_mut()?;
        let passed = runner.passed;
        (runner.returned, runner.inherit, runner.passed) = outer;
        runner.added = waiting;
        Some(passed)
    }

    /// [`Self::function_check`] for a condition of `execute`, which says why it could not
    /// run and does not pass then.
    pub(crate) fn function_passes(&mut self, by: &Source, name: &str) -> bool {
        self.function_check(by, name).unwrap_or_else(|why| {
            self.reply(by, &why);
            false
        })
    }

    /// Runs `name` now and says whether it returned something other than 0.
    ///
    /// # Errors
    ///
    /// Why there is no such function to run.
    pub(crate) fn function_check(&mut self, by: &Source, name: &str) -> Result<bool, String> {
        let mut passed = Ok(false);
        self.function_scope(by, |st| {
            let mut called = Ok(());
            let ran = st.apart(|st| {
                called = st.call_function(by, name, None, Some(&Then::Condition));
            });
            if ran.is_none() {
                tracing::warn!("`execute if function {name}` nests deeper than {MAX_DEPTH}");
            }
            passed = called.map(|()| ran.unwrap_or(false));
        });
        passed
    }

    /// Runs the line `what` and returns what the functions that it calls itself return,
    /// added up as `execute store result` adds them. `None` if none returns a value.
    pub(crate) fn returned_by(&mut self, what: impl FnOnce(&mut Self)) -> Option<i32> {
        let outer = (
            std::mem::replace(&mut self.functions.asking, true),
            self.functions.sum.take(),
        );
        if self.functions.runner.is_none() {
            what(self);
        } else if self.apart(what).is_none() {
            tracing::warn!("a plugin's command nests deeper than {MAX_DEPTH} in functions");
            self.functions.outcome = Some(0);
        }
        let sum = self.functions.sum.take();
        (self.functions.asking, self.functions.sum) = outer;
        sum
    }
}
