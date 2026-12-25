//! The grammar of `execute`: one table that both reads a chain and builds the tree that the
//! client gets.

use std::collections::BTreeMap;

use super::matching::prefix;
use super::{Node, NodeKind, Redirect, Syntax, parse_syntax};

/// What one step of a chain does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `as <targets>`.
    As,
    /// `at <targets>`.
    At,
    /// `positioned <pos>`.
    Positioned,
    /// `positioned as <targets>`.
    PositionedAs,
    /// `rotated <rotation>`.
    Rotated,
    /// `rotated as <targets>`.
    RotatedAs,
    /// `facing <pos>`.
    Facing,
    /// `facing entity <targets> <anchor>`.
    FacingEntity,
    /// `align <axes>`.
    Align,
    /// `anchored <anchor>`.
    Anchored,
    /// `in <dimension>`.
    In,
    /// `if entity <targets>` and `unless entity`.
    Entity,
    /// `if block <pos> <block>`.
    Block,
    /// `if blocks <start> <end> <destination> all|masked`.
    Blocks,
    /// `if dimension <dimension>`.
    Dimension,
    /// `if loaded <pos>`.
    Loaded,
    /// `if biome <pos> <biome>`.
    Biome,
    /// `if function <name>`, which may not end a chain.
    Function,
}

impl Op {
    /// Whether the step is a condition, which may end a chain.
    #[must_use]
    pub fn is_condition(self) -> bool {
        matches!(
            self,
            Self::Entity
                | Self::Block
                | Self::Blocks
                | Self::Dimension
                | Self::Loaded
                | Self::Biome
                | Self::Function
        )
    }

    /// Whether a chain may end in the step.
    #[must_use]
    pub fn ends(self) -> bool {
        self.is_condition() && self != Self::Function
    }
}

/// The steps that change the source.
const MODIFIERS: [(Op, &str); 11] = [
    (Op::As, "as <targets:entities>"),
    (Op::At, "at <targets:entities>"),
    (Op::PositionedAs, "positioned as <targets:entities>"),
    (Op::Positioned, "positioned <pos:position>"),
    (Op::RotatedAs, "rotated as <targets:entities>"),
    (Op::Rotated, "rotated <rotation:rotation>"),
    (
        Op::FacingEntity,
        "facing entity <targets:entities> <anchor:eyes|feet>",
    ),
    (Op::Facing, "facing <pos:position>"),
    (Op::Align, "align <axes:word>"),
    (Op::Anchored, "anchored <anchor:eyes|feet>"),
    (Op::In, "in <dimension:word>"),
];

/// The conditions, after `if` or `unless`.
const CONDITIONS: [(Op, &str); 7] = [
    (Op::Entity, "entity <targets:entities>"),
    (Op::Block, "block <pos:block_pos> <block:block_predicate>"),
    (
        Op::Blocks,
        "blocks <start:block_pos> <end:block_pos> <destination:block_pos> <mode:all|masked>",
    ),
    (Op::Dimension, "dimension <dimension:word>"),
    (Op::Loaded, "loaded <pos:block_pos>"),
    (Op::Biome, "biome <pos:block_pos> <biome:biome>"),
    (Op::Function, "function <name:word>"),
];

/// Every step with its syntax, the conditions once with `if` and once with `unless`.
fn steps() -> impl Iterator<Item = (Op, bool, Syntax)> {
    let modifiers = MODIFIERS
        .iter()
        .map(|(op, s)| (*op, false, (*s).to_owned()));
    let conditions = [("if", false), ("unless", true)]
        .into_iter()
        .flat_map(|(word, not)| {
            CONDITIONS
                .iter()
                .map(move |(op, s)| (*op, not, format!("{word} {s}")))
        });
    // The table is checked by a test.
    modifiers
        .chain(conditions)
        .filter_map(|(op, not, text)| Some((op, not, parse_syntax(&text).ok()?)))
}

/// One step of a chain as it was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What it does.
    pub op: Op,
    /// Whether it was written with `unless`.
    pub not: bool,
    /// The text of each argument by name.
    pub args: BTreeMap<String, String>,
}

impl Step {
    /// The text of an argument, empty when the step has none of this name.
    #[must_use]
    pub fn arg(&self, name: &str) -> &str {
        self.args.get(name).map_or("", String::as_str)
    }
}

/// What follows `execute`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain<'a> {
    /// The steps in order.
    pub steps: Vec<Step>,
    /// The command after `run`; `None` when the chain ends in a condition.
    pub run: Option<&'a str>,
}

fn here(line: &str, rest: &str) -> String {
    let at = line.len() - rest.len();
    let head = line.get(..at).unwrap_or(line);
    format!("Incorrect argument for command: execute {head}<--[HERE]")
}

/// Reads the arguments of `execute`.
///
/// # Errors
///
/// Where the chain stopped making sense.
pub fn parse_chain(line: &str) -> Result<Chain<'_>, String> {
    let table: Vec<_> = steps().collect();
    let mut done = Vec::new();
    let mut rest = line.trim_start();
    loop {
        if let Some(command) = rest.strip_prefix("run ") {
            return Ok(Chain {
                steps: done,
                run: Some(command.trim_start()),
            });
        }
        if rest.is_empty() && done.last().is_some_and(|s: &Step| s.op.ends()) {
            return Ok(Chain {
                steps: done,
                run: None,
            });
        }
        let (op, not, args, used) = table
            .iter()
            .find_map(|(op, not, syntax)| {
                let (args, used) = prefix(syntax, rest)?;
                Some((*op, *not, args, used))
            })
            .ok_or_else(|| here(line, rest))?;
        done.push(Step { op, not, args });
        rest = rest.get(used..).unwrap_or_default().trim_start();
    }
}

/// The tree below `execute`: after a step the chain goes on, and `run` takes any command.
#[must_use]
pub(super) fn tree(name: &str) -> Node {
    let mut root = Node::new(NodeKind::Literal(name.to_owned()));
    for (op, _, syntax) in steps() {
        root.add(&syntax, Some(Redirect::Execute), op.ends());
    }
    let mut run = Node::new(NodeKind::Literal("run".to_owned()));
    run.redirect = Some(Redirect::Root);
    root.children.push(run);
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_of_the_table_parses() {
        assert_eq!(steps().count(), MODIFIERS.len() + 2 * CONDITIONS.len());
    }

    #[test]
    fn a_chain_is_read_step_by_step() {
        let chain =
            parse_chain("as @e[type=item, limit=1] at @s if block ~ ~-1 ~ stone run say a b");
        let read = chain.map(|c| {
            let ops: Vec<Op> = c.steps.iter().map(|s| s.op).collect();
            (ops, c.run.map(str::to_owned))
        });
        let ops = vec![Op::As, Op::At, Op::Block];
        assert_eq!(read, Ok((ops, Some("say a b".to_owned()))));
        assert!(parse_chain("if entity @a").is_ok_and(|c| c.run.is_none()));
        for bad in ["", "as @a", "sideways 1 run list", "if block 1 2 run list"] {
            assert!(parse_chain(bad).is_err(), "{bad}");
        }
    }
}
