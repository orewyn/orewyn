//! `return` and `return run`: ends the call on top and hands its value to who waits for it.

use std::sync::Arc;

use super::run::{MAX_DEPTH, Then};
use super::runner::Item;
use crate::kernel::commands::Source;
use crate::kernel::tick::State;

impl State {
    /// Pops the frames of the call on top and returns what they answer to.
    fn pop_call(&mut self) -> Option<(Then, Arc<str>, u32)> {
        let runner = self.functions.runner.as_mut()?;
        // Above it, what a plugin's command asked for stays.
        let lines = |i: &Item| matches!(i, Item::Lines(_));
        let mut at = runner.stack.iter().rposition(lines)?;
        let Item::Lines(top) = runner.stack.remove(at) else {
            return None;
        };
        while at > 0 && matches!(&runner.stack[at - 1], Item::Lines(f) if f.call == top.call) {
            at -= 1;
            runner.stack.remove(at);
        }
        Some((top.then, top.name, top.call))
    }

    /// `return <value>`.
    pub(crate) fn return_from(&mut self, value: i32) {
        let inherited = self
            .functions
            .runner
            .as_mut()
            .and_then(|r| r.inherit.take());
        if let Some((then, name, _)) = inherited.or_else(|| self.pop_call()) {
            self.answer_call(&then, &name, value);
        }
        if let Some(runner) = self.functions.runner.as_mut() {
            runner.returned = true;
        }
    }

    /// `return run <command>`: the function ends, and its value is the command's.
    pub(crate) fn return_run(&mut self, by: &Source, command: &str) {
        if self.functions.depth >= MAX_DEPTH {
            return self.reply(by, "Too many nested `return run`");
        }
        self.functions.depth += 1;
        self.return_run_nested(by, command);
        self.functions.depth -= 1;
    }

    fn return_run_nested(&mut self, by: &Source, command: &str) {
        let by = &Source {
            nested: true,
            ..by.clone()
        };
        // A `return run` inside one already answers where the outer one does.
        let returning = self
            .functions
            .runner
            .as_ref()
            .is_some_and(|r| r.inherit.is_some());
        let popped = if returning { None } else { self.pop_call() };
        let Some((mut then, name, call)) = popped else {
            // Outside a function it runs the command and no more.
            let _ = self.run_part(by, command);
            return;
        };
        if let Then::Report { zero, .. } = &mut then {
            *zero = true;
        }
        let Some(runner) = self.functions.runner.as_mut() else {
            return;
        };
        let before = runner.added.len();
        runner.inherit = Some((then, name, call));
        self.functions.outcome = None;
        if self.parse_command(by, command).is_ok() {
            let _ = self.run_part(by, command);
        } else {
            self.functions.outcome = Some(0);
        }
        let value = self.functions.outcome.take().unwrap_or(1);
        let Some(runner) = self.functions.runner.as_mut() else {
            return;
        };
        runner.returned = true;
        let called = runner.added.len() > before;
        if let Some((then, name, _)) = runner.inherit.take()
            && !called
        {
            self.answer_call(&then, &name, value);
        }
    }
}
