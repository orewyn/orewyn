//! The vanilla audit: every entry of a vanilla registry with its owner and its state.
//!
//! Each table is committed text, one row on each line, `#` starting a comment line:
//!
//! `entries | owner | state | note`
//!
//! `owner` is who should run the behaviour by the line in `docs/design/core.md`, not where its
//! code is today. A row is never a reason to build something in Orewyn: the line decides, and the
//! row follows it.
//!
//! `entries` is one name, or several split by spaces, where `*` stands for any text, so
//! that one row covers a family such as `*_wool`. `state` is `done`, with its evidence in
//! the note, `none` for what nobody builds, with the reason in the note, or the open issue
//! as `<repository>#<number>`. No row names a closed issue, which `cargo xtask audit-issues`
//! checks. A row `entries | =class` points at the row of that block class
//! in `blocks.txt`, for items that place their block. `cargo xtask docs` writes the page from the tables alone;
//! the tests compare each table with the registry of the extracted vanilla data.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};

/// One table of the page.
pub struct Table {
    /// Its heading.
    pub title: &'static str,
    /// What it has a row for.
    pub entries: Entries,
    /// The committed rows.
    pub text: &'static str,
}

/// The entries of vanilla that a table covers, as the extracted data names them.
pub enum Entries {
    /// A registry of `reports/registries.json`.
    Registry(&'static str),
    /// The commands of `reports/commands.json`, aliases included.
    Commands,
    /// The mobs: the living entities of `reports/spawn.json` that have a mind.
    Mobs,
    /// The block classes: the first class of each block in `reports/block_classes.json`.
    BlockClasses,
}

impl Entries {
    fn describe(&self) -> String {
        match self {
            Self::Registry(name) => format!("The registry `{name}`"),
            Self::Commands => "The commands of `reports/commands.json`, aliases included".into(),
            Self::Mobs => "The living entities of `reports/spawn.json` that have a mind".into(),
            Self::BlockClasses => "The block classes of `reports/block_classes.json`".into(),
        }
    }
}

/// The block rows, which item rows point at.
const BLOCKS: &str = include_str!("blocks.txt");

/// Every table of the page. A new one is a file here and a line in this list.
pub const TABLES: &[Table] = &[
    Table {
        title: "Game rules",
        entries: Entries::Registry("minecraft:game_rule"),
        text: include_str!("game-rules.txt"),
    },
    Table {
        title: "Commands",
        entries: Entries::Commands,
        text: include_str!("commands.txt"),
    },
    Table {
        title: "Entity types: bodies",
        entries: Entries::Registry("minecraft:entity_type"),
        text: include_str!("entity-bodies.txt"),
    },
    Table {
        title: "Mobs: minds",
        entries: Entries::Mobs,
        text: include_str!("mob-minds.txt"),
    },
    Table {
        title: "Blocks",
        entries: Entries::BlockClasses,
        text: BLOCKS,
    },
    Table {
        title: "Items",
        entries: Entries::Registry("minecraft:item"),
        text: include_str!("items.txt"),
    },
];

/// Where an entry stands.
enum State<'a> {
    Done,
    Nobody,
    Open(&'a str, u32),
}

struct Row<'a> {
    entries: Vec<&'a str>,
    owner: &'a str,
    state: State<'a>,
    note: Cow<'a, str>,
}

/// The row of the block class `class`, for `entries` that place such a block.
fn pointed<'a>(entries: &'a str, class: &str, root: &Path) -> Result<Row<'a>> {
    let block = rows(BLOCKS, root)?
        .into_iter()
        .find(|row| row.entries.contains(&class))
        .with_context(|| format!("no block row for {class}"))?;
    Ok(Row {
        entries: entries.split_whitespace().collect(),
        note: format!("Places its block: see the row of `{class}`").into(),
        ..block
    })
}

fn state(text: &str) -> Result<State<'_>> {
    Ok(match text {
        "done" => State::Done,
        "none" => State::Nobody,
        _ => {
            let (repository, number) = text
                .split_once('#')
                .filter(|(repository, _)| !repository.is_empty())
                .context("the state is not `done`, `none` or `<repository>#<number>`")?;
            State::Open(repository, number.parse().context("the issue number")?)
        }
    })
}

fn row<'a>(line: &'a str, root: &Path) -> Result<Row<'a>> {
    let fields: Vec<&str> = line.split('|').map(str::trim).collect();
    if let [entries, pointer] = fields[..]
        && let Some(class) = pointer.strip_prefix('=')
    {
        return pointed(entries, class, root);
    }
    let [entries, owner, stands, note] = fields[..] else {
        bail!("a row is `entries | owner | state | note`");
    };
    ensure!(!entries.is_empty(), "no entry");
    ensure!(!owner.is_empty(), "no owner");
    let state = state(stands)?;
    ensure!(
        !note.is_empty() || matches!(state, State::Open(..)),
        "`done` needs its evidence and `none` its reason"
    );
    // The paths of this repository in a note must exist, so that evidence cannot rot.
    for path in note.split('`').skip(1).step_by(2) {
        ensure!(
            !path.starts_with("crates/") || root.join(path).exists(),
            "{path} does not exist"
        );
    }
    Ok(Row {
        entries: entries.split_whitespace().collect(),
        owner,
        state,
        note: note.into(),
    })
}

fn rows<'a>(table: &'a str, root: &Path) -> Result<Vec<Row<'a>>> {
    table
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(at, line)| row(line, root).with_context(|| format!("line {}: {line}", at + 1)))
        .collect()
}

fn section(out: &mut String, table: &Table, root: &Path) -> Result<()> {
    let rows = rows(table.text, root).with_context(|| table.title.to_owned())?;
    let mut counts = BTreeMap::new();
    for row in &rows {
        let what = match row.state {
            State::Done => "done",
            State::Nobody => "not built by anybody",
            State::Open(..) => "open",
        };
        *counts.entry((row.owner, what)).or_insert(0_usize) += 1;
    }
    let counts: Vec<String> = counts
        .iter()
        .map(|((owner, what), n)| format!("{n} {what} in {owner}"))
        .collect();
    let _ = write!(
        out,
        "\n## {}\n\n{}. Rows: {}.\n\n| Entry | Owner | State | Evidence or reason |\n|---|---|---|---|\n",
        table.title,
        table.entries.describe(),
        counts.join(", ")
    );
    for row in rows {
        let entries: Vec<String> = row.entries.iter().map(|e| format!("`{e}`")).collect();
        let state = match row.state {
            State::Done => "done".to_owned(),
            State::Nobody => "nobody builds it".to_owned(),
            State::Open(repository, n) => format!(
                "open: [{repository}#{n}](https://github.com/orewyn/{repository}/issues/{n})"
            ),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {state} | {} |",
            entries.join(", "),
            row.owner,
            row.note
        );
    }
    Ok(())
}

/// The page, after `header`. `root` is the workspace, where the evidence paths lie.
pub fn reference(header: &str, root: &Path) -> Result<String> {
    let mut out = format!(
        "{header}# Vanilla audit\n\nEach entry of vanilla, who owns it by [the line](../design/core.md#the-line), and where it stands. The tables are in `crates/orewyn/src/bin/xtask/audit/`. A test fails when the game has an entry without a row.\n"
    );
    for table in TABLES {
        section(&mut out, table, root)?;
    }
    Ok(out)
}

pub(crate) mod issues;
#[cfg(test)]
mod tests;
