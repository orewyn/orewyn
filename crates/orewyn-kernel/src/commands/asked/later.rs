//! The lines that a plugin's command asks for while a function or `execute` runs it. They
//! go on the runner's stack and not the program's, so only `max_command_sequence_length`
//! bounds how deep they go
//! ([ADR-3690](../../../../../docs/adr/ADR-3690-plugin-lines-run-from-the-function-stack.md)).

use std::sync::Arc;

use super::{AskKind, Asked, FROM};
use crate::kernel::commands::Source;
use crate::kernel::commands::function::{Item, Then};
use crate::kernel::tick::State;

/// Where the calls of a `return run` answer, as the runner keeps it.
type Inherit = (Then, Arc<str>, u32);

/// A line that waits on the stack.
#[derive(Debug)]
pub(crate) struct Step {
    pub(super) ask: Asked,
    /// Made while the command that asked still waited, so that it keeps its rights.
    pub(super) by: Source,
    /// Whether what it calls counts for a line that a plugin waits on.
    asking: bool,
    /// Where its value goes when a `return run` ran the command that asked.
    inherit: Option<Inherit>,
}

/// The end of a line with a tag, under the functions that it called.
#[derive(Debug)]
pub(crate) struct Finish {
    ask: Asked,
    /// What the line gave by itself, where no function returns a value.
    own: Option<i32>,
    /// The sum and the words of the line that waits under this one.
    outer: (Option<i32>, Option<String>),
}

/// What waits on the runner's stack beside the functions.
#[derive(Debug)]
pub(crate) enum Later {
    Run(Step),
    Finish(Finish),
}

impl State {
    /// Runs the lines that one call of a plugin asked for, in their order.
    pub(crate) fn run_all_asked(&mut self, lines: &[Box<Asked>]) {
        // Once one waits on the stack, those after it wait behind it.
        let mut waits = false;
        let calls = self.added_calls();
        for ask in lines {
            if self.functions.runner.is_none() || !waits && self.runs_now(ask.kind, calls) {
                self.run_asked(ask);
            } else {
                self.defer_asked(ask);
                waits = true;
            }
        }
    }

    /// Whether what is asked inside a function runs while the command that asked still
    /// waits, of which the stack has `calls` calls already.
    fn runs_now(&self, kind: AskKind, calls: usize) -> bool {
        match kind {
            // A `return` with a value calls nothing, and `execute` has to see it at once.
            AskKind::Return(_) => true,
            // Words change nothing of the lines that wait, and the command takes the
            // result that their answer gives only until it ends
            // ([ADR-4001](../../../../../docs/adr/ADR-4001-words-are-resolved-while-the-command-waits.md)).
            // Behind the lines that an earlier answer made, they wait as these do.
            AskKind::Resolve => {
                self.functions.runner.as_ref().is_some_and(|r| !r.halted)
                    && self.added_calls() == calls
            }
            _ => false,
        }
    }

    fn defer_asked(&mut self, ask: &Asked) {
        let by = self.asked_source(ask);
        let asking = self.functions.asking;
        let Some(runner) = self.functions.runner.as_mut() else {
            return;
        };
        if matches!(ask.kind, AskKind::Return(_) | AskKind::ReturnRun) {
            // An `execute` that runs this command stops here, as for a built-in `return`.
            runner.returned = true;
        }
        let step = Step {
            ask: ask.clone(),
            by,
            asking,
            inherit: runner.inherit.take(),
        };
        let later = Box::new(Later::Run(step));
        runner.added.push(Item::Later(later));
    }

    /// Runs what waited on the stack. Once the sequence stopped, only the ends of lines do,
    /// so that who waits for them is answered.
    pub(crate) fn run_later(&mut self, later: Later) {
        match later {
            Later::Run(step) => {
                if self.functions.runner.as_ref().is_some_and(|r| !r.halted) {
                    self.run_step(step);
                }
            }
            Later::Finish(end) => self.finish_line(end),
        }
    }

    fn run_step(&mut self, step: Step) {
        let Step {
            ask,
            by,
            asking,
            inherit,
        } = step;
        let returns = inherit.is_some();
        if let Some(runner) = self.functions.runner.as_mut() {
            runner.inherit = inherit;
        }
        let calls = self.added_calls();
        if matches!(ask.kind, AskKind::Line | AskKind::Function) {
            self.start_line(&ask, &by, asking, returns.then_some(calls));
        } else {
            self.run_bounded(&ask, &by);
            if returns {
                self.settle_return(calls, None);
            }
        }
    }

    fn added_calls(&self) -> usize {
        self.functions.runner.as_ref().map_or(0, |r| r.added.len())
    }

    /// Answers a `return run` whose line called nothing with the line's own value.
    fn settle_return(&mut self, calls: usize, own: Option<i32>) {
        let called = self.added_calls() > calls;
        let inherit = self
            .functions
            .runner
            .as_mut()
            .and_then(|r| r.inherit.take());
        if let Some((then, name, _)) = inherit
            && !called
        {
            self.answer_call(&then, &name, own.unwrap_or(1));
        }
    }

    /// Runs a line up to the functions that it calls, which run from the stack after it.
    fn start_line(&mut self, ask: &Asked, by: &Source, asking: bool, returns: Option<usize>) {
        let function = ask.kind == AskKind::Function;
        let wanted = ask.tag != 0;
        let outer = wanted.then(|| {
            let said = self.asked.said.replace(String::new());
            (self.functions.sum.take(), said)
        });
        let depth = self.asked.depth;
        self.asked.depth = depth + 1;
        let by_before = std::mem::replace(&mut self.asked.by, ask.plugin.clone());
        let before = self.functions.outcome.take();
        let was_asking = std::mem::replace(&mut self.functions.asking, wanted || asking);
        // The command that asked has paid for a `function` of its own.
        let ran = if function {
            self.run_function(by, &ask.line)
        } else {
            self.charge_function(1) && self.run_part(by, &ask.line).is_ok()
        };
        self.functions.asking = was_asking;
        self.forget_wanted_name();
        let own = self
            .functions
            .outcome
            .take()
            .or_else(|| (!ran).then_some(0));
        self.functions.outcome = before;
        self.asked.by = by_before;
        self.asked.depth = depth;
        if let Some(calls) = returns {
            self.settle_return(calls, own);
        }
        if let (Some(outer), Some(runner)) = (outer, self.functions.runner.as_mut()) {
            let end = Finish {
                ask: ask.clone(),
                own,
                outer,
            };
            let later = Box::new(Later::Finish(end));
            runner.added.push(Item::Later(later));
        }
    }

    fn finish_line(&mut self, end: Finish) {
        let Finish { ask, own, outer } = end;
        let returned = std::mem::replace(&mut self.functions.sum, outer.0);
        let said = std::mem::replace(&mut self.asked.said, outer.1);
        let result = returned.or(own).unwrap_or(1);
        self.answer_result(&ask, FROM, result, said.unwrap_or_default());
    }
}
