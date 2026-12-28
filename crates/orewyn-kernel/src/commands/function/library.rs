//! The functions that passed the command parser, and the tags over them.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::command::CommandSpec;
use crate::model::function::{Function, FunctionLine, Functions, resolve_tags};

/// The tags that run by themselves.
const LOAD: &str = "minecraft:load";
const TICK: &str = "minecraft:tick";

/// One function, ready to call.
#[derive(Debug)]
pub(crate) struct Ready {
    pub source: Function,
    /// The lines of a function without macros, shared by all of its calls.
    pub plain: Option<Arc<[String]>>,
}

#[derive(Debug, Default)]
pub(crate) struct Library {
    pub functions: BTreeMap<String, Arc<Ready>>,
    pub tags: BTreeMap<String, Vec<String>>,
}

impl Library {
    /// Keeps the functions whose lines `check` takes; a function with a line that it
    /// refuses is named in the log and left out, as vanilla does.
    pub(super) fn link(
        found: &Functions,
        specs: &[CommandSpec],
        check: impl Fn(&[CommandSpec], &str) -> Result<(), String>,
    ) -> Self {
        let mut out = Self::default();
        'next: for (id, function) in &found.functions {
            for line in &function.lines {
                if let FunctionLine::Command(command) = line
                    && let Err(why) = check(specs, command)
                {
                    tracing::warn!(
                        minecraft.function.id = %id,
                        minecraft.command.line = %command,
                        exception.message = %why,
                        "a function is left out"
                    );
                    continue 'next;
                }
            }
            let plain = function.lines.iter().map(|l| match l {
                FunctionLine::Command(c) => Some(c.clone()),
                FunctionLine::Macro(..) => None,
            });
            let ready = Ready {
                plain: plain.collect::<Option<Vec<_>>>().map(Into::into),
                source: function.clone(),
            };
            out.functions.insert(id.clone(), Arc::new(ready));
        }
        let has = |id: &str| out.functions.contains_key(id);
        out.tags = resolve_tags(&found.tags, &has, |tag, entry| {
            tracing::warn!(
                minecraft.function.id = %tag,
                "a function tag is left out: nothing has {entry}"
            );
        })
        .into_iter()
        .map(|(n, list)| (n.to_owned(), list.into_iter().map(str::to_owned).collect()))
        .collect();
        out
    }

    pub(super) fn tag(&self, tag: &str) -> &[String] {
        self.tags.get(tag).map_or(&[], Vec::as_slice)
    }

    pub(super) fn load(&self) -> &[String] {
        self.tag(LOAD)
    }

    pub(super) fn tick(&self) -> &[String] {
        self.tag(TICK)
    }
}
