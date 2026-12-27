//! Calls of a function or of a tag, `execute if function`, and `minecraft:load` and
//! `minecraft:tick`.

use std::sync::Arc;

use super::library::{Library, Ready};
use super::run::{Frame, MAX_DEPTH, Then};
use crate::kernel::commands::block_arg::full_id;
use crate::kernel::commands::{Heard, Source};
use crate::kernel::tick::State;
use crate::model::function::Arguments;

/// The level of the functions that run by themselves.
const LEVEL: u8 = 2;

impl State {
    /// The functions, checked against the commands once.
    pub(super) fn library(&mut self) -> Arc<Library> {
        if let Some(library) = &self.functions.library {
            return Arc::clone(library);
        }
        let specs = self.specs(LEVEL);
        let found = Arc::clone(&self.commands.functions);
        let library = Arc::new(Library::link(&found, &specs, |specs, line| {
            Self::check_line(specs, line)
        }));
        self.functions.library = Some(Arc::clone(&library));
        library
    }

    /// The frames of one call: each function instantiated and checked.
    fn lines_of(
        &self,
        id: &str,
        ready: &Ready,
        arguments: Option<&Arguments>,
    ) -> Result<Arc<[String]>, String> {
        if let Some(plain) = &ready.plain {
            return Ok(Arc::clone(plain));
        }
        let lines = ready.source.instantiate(id, arguments)?;
        let specs = self.functions.specs.as_ref().map(|(_, s)| Arc::clone(s));
        let specs = specs.unwrap_or_default();
        for line in lines.iter() {
            Self::check_line(&specs, line)
                .map_err(|why| format!("Command '{line}' caused error: {why}"))?;
        }
        Ok(lines)
    }

    /// Adds the calls of `name`, a function or `#` and a tag. `then` is who hears the value,
    /// which without it is the sender.
    pub(crate) fn call_function(
        &mut self,
        by: &Source,
        name: &str,
        arguments: Option<&Arguments>,
        then: Option<&Then>,
    ) -> Result<(), String> {
        let library = self.library();
        let (tag, ids) = match name.strip_prefix('#') {
            Some(tag) => {
                let tag = full_id(tag);
                let ids = library.tags.get(&tag);
                let ids = ids.ok_or_else(|| format!("Unknown function tag '{tag}'"))?;
                if ids.is_empty() {
                    return Err(format!("Can't find any functions for name #{tag}"));
                }
                (true, ids.clone())
            }
            None => (false, vec![full_id(name)]),
        };
        let mut ready = Vec::new();
        for id in ids {
            let found = library.functions.get(&id);
            let found = found.ok_or_else(|| format!("Unknown function '{id}'"))?;
            let lines = self
                .lines_of(&id, found, arguments)
                .map_err(|why| format!("Failed to instantiate function {id}: {why}"))?;
            ready.push((Arc::<str>::from(id), lines, found.plain.is_none()));
        }
        if then.is_none() {
            let names: Vec<&str> = ready.iter().map(|(n, ..)| n.as_ref()).collect();
            let plural = if tag { "s" } else { "" };
            let said = format!("Running function{plural} {}", names.join(", "));
            self.success(by, &said);
        }
        self.add_calls(by, ready, then);
        Ok(())
    }

    fn add_calls(
        &mut self,
        by: &Source,
        ready: Vec<(Arc<str>, Arc<[String]>, bool)>,
        then: Option<&Then>,
    ) {
        let Some(runner) = self.functions.runner.as_mut() else {
            return;
        };
        let inherited = runner.inherit.clone();
        // One call for a condition and for `return run`; else one for each function.
        let shared = then.is_some() || inherited.is_some();
        runner.calls += 1;
        for (at, (name, lines, expanded)) in ready.into_iter().enumerate() {
            // Each frame past the first of a line is work of its own, whether a tag or
            // `execute` made it, and so are the lines that a macro copied for this call.
            let copied = if expanded {
                lines.len() + lines.iter().map(String::len).sum::<usize>() / 256
            } else {
                0
            };
            let cost = usize::from(!runner.added.is_empty()) + copied;
            if !runner.take(cost) {
                return;
            }
            if !shared && at > 0 {
                runner.calls += 1;
            }
            let (then, name, call) = match (&inherited, &then) {
                (Some((then, outer, call)), None) => (then.clone(), Arc::clone(outer), *call),
                (_, Some(then)) => (Then::clone(then), name, runner.calls),
                _ => (
                    Then::Report {
                        to: by.clone(),
                        zero: false,
                    },
                    name,
                    runner.calls,
                ),
            };
            let mut source = by.clone();
            source.level = source.level.max(LEVEL);
            source.heard = Heard::Nothing;
            runner.added.push(Frame {
                name,
                lines,
                next: 0,
                call,
                source,
                then,
            });
        }
    }

    /// Runs `name` now and says whether it returned something other than 0.
    pub(crate) fn function_passes(&mut self, by: &Source, name: &str) -> bool {
        let mut passed = false;
        self.function_scope(by, |st| {
            if st.functions.depth >= MAX_DEPTH {
                tracing::warn!("`execute if function {name}` nests deeper than {MAX_DEPTH}");
                return;
            }
            let Some(runner) = st.functions.runner.as_mut() else {
                return;
            };
            // The calls that wait keep their place behind this one.
            let waiting = std::mem::take(&mut runner.added);
            let outer = (runner.returned, runner.inherit.take(), runner.passed);
            let base = runner.stack.len();
            runner.passed = false;
            st.functions.depth += 1;
            if let Err(why) = st.call_function(by, name, None, Some(&Then::Condition)) {
                st.reply(by, &why);
            }
            st.drive(base);
            st.functions.depth -= 1;
            if let Some(runner) = st.functions.runner.as_mut() {
                passed = runner.passed;
                (runner.returned, runner.inherit, runner.passed) = outer;
                runner.added = waiting;
            }
        });
        passed
    }

    /// The sender of the functions that the server runs itself, at the spawn of `world`.
    fn server_source(&self, world: &str) -> Source {
        let (x, y, z) = self.worlds.spawn(world).unwrap_or_default();
        Source {
            level: LEVEL,
            world: world.to_owned(),
            position: [x, y, z],
            heard: Heard::Nothing,
            ..self.source(None)
        }
    }

    /// Runs the function `id` of a test environment in `world` now, as the server does, with a
    /// budget of its own even where another function runs. One that cannot run is logged.
    pub(crate) fn run_server_function(&mut self, world: &str, id: &str) {
        let by = self.server_source(world);
        let outer = (
            self.functions.runner.take(),
            self.functions.specs.take(),
            self.functions.outcome.take(),
        );
        self.functions.in_environment = true;
        self.function_scope(&by, |st| {
            if let Err(why) = st.call_function(&by, id, None, None) {
                tracing::warn!(
                    minecraft.function.id = %id,
                    exception.message = %why,
                    "a test environment function did not run"
                );
            }
        });
        self.functions.in_environment = false;
        (
            self.functions.runner,
            self.functions.specs,
            self.functions.outcome,
        ) = outer;
    }

    /// Runs `minecraft:load` once, and `minecraft:tick` unless the worlds are paused. One
    /// budget bounds all of a tick's functions.
    pub(crate) fn tick_functions(&mut self, paused: bool) {
        if self.commands.functions.functions.is_empty() {
            return;
        }
        let library = self.library();
        let mut names = Vec::new();
        if !std::mem::replace(&mut self.functions.loaded, true) {
            names.extend_from_slice(library.load());
        }
        if !paused {
            names.extend_from_slice(library.tick());
        }
        if names.is_empty() {
            return;
        }
        let world = self.worlds.default_world().to_owned();
        let by = self.server_source(&world);
        self.start_runner(LEVEL, &world);
        for name in names {
            // Each is in the library, and a tick has no sender to tell what went wrong.
            if let Err(why) = self.call_function(&by, &name, None, None) {
                tracing::warn!(
                    minecraft.function.id = %name,
                    exception.message = %why,
                    "a tagged function did not run"
                );
            }
        }
        self.drive(0);
        self.end_runner();
        self.forget_wanted_name();
    }
}
