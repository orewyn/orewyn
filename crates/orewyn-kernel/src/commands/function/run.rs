//! Runs functions from a stack of its own, so that one that calls itself does not grow the
//! stack of the program, and one budget of commands bounds all of it.

use std::sync::Arc;

use orewyn_shared::world::game_rules::MAX_COMMAND_SEQUENCE_LENGTH;

use super::library::Library;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::CommandSpec;

use super::super::{Heard, Source};

/// The most that `max_command_sequence_length` counts for, sixteen times its default.
const CEILING: usize = 1 << 20;
/// Vanilla's level of a function's sender: `function` and what runs by itself have it at least.
const SENDER_LEVEL: u8 = 2;
/// How deep `execute if function` and `return run` may nest, which run on the program's
/// stack.
pub(super) const MAX_DEPTH: u32 = 32;

/// Who hears the value that a call returns.
#[derive(Debug, Clone)]
pub(crate) enum Then {
    /// The sender of `function`; a tail of `return run` also answers 0 where nothing is
    /// returned. `asked`: the value also counts for the line that a plugin waits on.
    Report { to: Source, zero: bool, asked: bool },
    /// `execute if function`.
    Condition,
}

/// One function that runs.
#[derive(Debug, Clone)]
pub(super) struct Frame {
    pub name: Arc<str>,
    pub lines: Arc<[String]>,
    pub next: usize,
    /// The frames of one call share it, so that a `return` ends all of them.
    pub call: u32,
    pub source: Source,
    pub then: Then,
}

#[derive(Debug, Default)]
pub(super) struct Runner {
    pub stack: Vec<Frame>,
    /// Calls of the command that runs, in the order they were made.
    pub added: Vec<Frame>,
    pub left: usize,
    pub most: usize,
    pub calls: u32,
    pub halted: bool,
    /// Whether the command that runs returned from its function.
    pub returned: bool,
    /// Whether a condition's call returned something other than 0.
    pub passed: bool,
    /// Where the calls of a `return run` command answer.
    pub inherit: Option<(Then, Arc<str>, u32)>,
}

impl Runner {
    /// Takes `cost` of the budget; over it, everything stops.
    pub(super) fn take(&mut self, cost: usize) -> bool {
        if let Some(left) = self.left.checked_sub(cost) {
            self.left = left;
            return true;
        }
        if !self.halted {
            tracing::info!(
                target: "orewyn::console",
                "Command execution stopped due to limit (executed {} commands)",
                self.most
            );
        }
        self.halted = true;
        self.stack.clear();
        self.added.clear();
        false
    }
}

/// What the functions of an instance need between commands.
#[derive(Debug, Default)]
pub(crate) struct FunctionState {
    pub(super) library: Option<Arc<Library>>,
    pub(super) runner: Option<Runner>,
    /// Whether the function of a test environment runs.
    pub(crate) in_environment: bool,
    /// Whether `minecraft:load` ran.
    pub(super) loaded: bool,
    /// The functions that advancements rewarded, each with its player, for the next tick.
    pub(crate) rewards: Vec<(EntityId, String)>,
    /// What the last command of `return run` answered: its value, or 0 for a failure.
    pub(crate) outcome: Option<i32>,
    /// Whether the calls made now are those of a line whose result a plugin asked for.
    pub(super) asking: bool,
    /// What those calls returned so far, added up.
    pub(super) sum: Option<i32>,
    /// How deep `execute if function` and `return run` are nested right now.
    pub(super) depth: u32,
    /// The commands of the level of the runner, built once.
    pub(crate) specs: Option<(u8, Arc<[CommandSpec]>)>,
}

impl FunctionState {
    /// Links the functions again on their next use, and runs `minecraft:load` again.
    pub(crate) fn reload(&mut self) {
        self.library = None;
        self.loaded = false;
    }

    /// Whether the line that runs is one of a function, or one that `execute` or `return`
    /// waits for.
    pub(crate) fn inside(&self) -> bool {
        self.depth > 0 || self.runner.is_some()
    }
}

impl State {
    /// Takes `cost` of the budget of the function that runs; `false` once it is used up.
    pub(crate) fn charge_function(&mut self, cost: usize) -> bool {
        self.functions.runner.as_mut().is_none_or(|r| r.take(cost))
    }

    /// Whether the command that just ran returned from its function.
    pub(crate) fn returned(&self) -> bool {
        self.functions.runner.as_ref().is_some_and(|r| r.returned)
    }

    /// Runs `what` with a runner, and then the functions that it called. Where a function
    /// already runs, `what` only adds its calls.
    pub(crate) fn function_scope(&mut self, by: &Source, what: impl FnOnce(&mut Self)) {
        if self.functions.runner.is_some() {
            return what(self);
        }
        self.start_runner(by.level, &by.world);
        // The command that brought us here is one of the sequence.
        if self.functions.runner.as_mut().is_some_and(|r| r.take(1)) {
            what(self);
            self.drive(0);
        }
        self.end_runner();
    }

    /// The level whose commands a function may hold.
    pub(super) fn read_level(&self) -> u8 {
        self.commands.function_level.unwrap_or(SENDER_LEVEL)
    }

    /// The level that a function runs at, at least.
    pub(super) fn run_level(&self) -> u8 {
        self.read_level().max(SENDER_LEVEL)
    }

    pub(super) fn start_runner(&mut self, level: u8, world: &str) {
        let rule = self.rules_of(world).int(MAX_COMMAND_SEQUENCE_LENGTH);
        let most = usize::try_from(rule).unwrap_or(0).min(CEILING);
        let level = level.max(self.run_level());
        self.functions.specs = Some((level, self.specs(level)));
        self.functions.runner = Some(Runner {
            left: most,
            most,
            ..Runner::default()
        });
    }

    pub(super) fn end_runner(&mut self) {
        self.functions.runner = None;
        self.functions.specs = None;
    }

    /// Moves the calls that the last command made onto the stack, the first on top.
    fn push_added(runner: &mut Runner) {
        let added = std::mem::take(&mut runner.added);
        runner.stack.extend(added.into_iter().rev());
    }

    /// Runs lines until the stack is `base` frames high again.
    pub(super) fn drive(&mut self, base: usize) {
        // What the lines call is not what the plugin's line called.
        let asking = std::mem::take(&mut self.functions.asking);
        self.run_lines(base);
        self.functions.asking = asking;
    }

    fn run_lines(&mut self, base: usize) {
        loop {
            let Some(runner) = self.functions.runner.as_mut() else {
                return;
            };
            Self::push_added(runner);
            if runner.halted || runner.stack.len() <= base {
                return;
            }
            let Some(frame) = runner.stack.last_mut() else {
                return;
            };
            let Some(line) = frame.lines.get(frame.next).cloned() else {
                self.end_frame();
                continue;
            };
            frame.next += 1;
            let mut source = frame.source.clone();
            source.heard = Heard::Nothing;
            source.nested = true;
            runner.returned = false;
            if runner.take(1) && self.parse_command(&source, &line).is_ok() {
                // Why it did not run is told to nobody.
                let _ = self.run_part(&source, &line);
                // Nothing in a function waits for a name, or the line of who called it
                // would run again.
                self.forget_wanted_name();
            }
        }
    }

    /// Drops the frame on top, which ran out of lines.
    fn end_frame(&mut self) {
        let Some(runner) = self.functions.runner.as_mut() else {
            return;
        };
        let Some(done) = runner.stack.pop() else {
            return;
        };
        let last = runner.stack.last().is_none_or(|f| f.call != done.call);
        if last && matches!(done.then, Then::Report { zero: true, .. }) {
            self.answer_call(&done.then, &done.name, 0);
        }
    }

    pub(super) fn answer_call(&mut self, then: &Then, name: &str, value: i32) {
        match then {
            Then::Report { to, asked, .. } => {
                if *asked {
                    let sum = self.functions.sum.unwrap_or(0);
                    self.functions.sum = Some(sum.saturating_add(value));
                }
                let said = format!("Function {name} returned {value}");
                self.success(&to.clone(), &said);
            }
            Then::Condition => {
                if let Some(runner) = self.functions.runner.as_mut() {
                    runner.passed = value != 0;
                }
            }
        }
    }
}
