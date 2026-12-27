//! The functions and function tags of data packs, as they were read
//! ([ADR-0515](../../../../../docs/adr/ADR-0515-functions-run-from-a-stack.md)).

mod parse;
mod tags;

use std::collections::BTreeMap;
use std::sync::Arc;

pub use parse::{FunctionError, parse_function};
pub use tags::{TagEntry, TagFile, resolve_tags};

use crate::wire::nbt::{NbtCompound, snbt};

/// The longest line that a macro may make.
pub const MAX_LINE: usize = 1 << 16;
/// The longest that all lines of one macro function may be together.
pub const MAX_EXPANDED: usize = 1 << 21;

/// The arguments of one call, `{name:value}`.
#[derive(Debug)]
pub struct Arguments(NbtCompound);

impl Arguments {
    /// Reads them from their text.
    ///
    /// # Errors
    ///
    /// The text is not one compound.
    pub fn parse(text: &str) -> Result<Self, String> {
        snbt::parse(text).map(Self).map_err(|e| e.to_string())
    }
}

/// One line of a function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionLine {
    /// A command, without its `/`.
    Command(String),
    /// A line that started with `$`: its text, and the names of its `$(name)` in order.
    Macro(String, Vec<String>),
}

/// The lines of one `.mcfunction` file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Function {
    /// In the order they run.
    pub lines: Vec<FunctionLine>,
}

/// Every function and tag of a world's data packs.
#[derive(Debug, Default)]
pub struct Functions {
    /// Each function by its ID, `namespace:path`.
    pub functions: BTreeMap<String, Function>,
    /// The entries of each tag by its ID, those of every pack.
    pub tags: BTreeMap<String, Vec<TagEntry>>,
}

impl Function {
    /// The commands to run, with `arguments` in place of each `$(name)`.
    ///
    /// # Errors
    ///
    /// An argument is missing, or a line grows longer than [`MAX_LINE`].
    pub fn instantiate(
        &self,
        id: &str,
        arguments: Option<&Arguments>,
    ) -> Result<Arc<[String]>, String> {
        let mut left = MAX_EXPANDED;
        let mut lines = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            let line = match line {
                FunctionLine::Command(command) => command.clone(),
                FunctionLine::Macro(text, _) => {
                    let arguments =
                        arguments.ok_or_else(|| format!("Missing arguments to function {id}"))?;
                    parse::substitute(id, text, &arguments.0)?
                }
            };
            left = left
                .checked_sub(line.len())
                .ok_or_else(|| format!("Function {id} grows too long"))?;
            lines.push(line);
        }
        Ok(lines.into())
    }
}
