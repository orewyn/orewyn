//! `cargo xtask skill-eval`: the parts of the manual skill evaluation of milestone 0.0.9
//! that a tool can do ([ADR 0153](../../../../docs/adr/0153-the-skill-evaluation-kit.md)).
//! It makes the project and the prompt of a task and scores what is in the folder
//! afterwards. It runs no agent and uses no network beyond what cargo does.

mod check;
mod tasks;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

use crate::{cargo_orewyn, workspace_root};
use tasks::{Start, TASKS, Task};

const USAGE: &str =
    "usage: cargo xtask skill-eval <list | setup <task> <dir> | check <task> <dir>>";

pub fn run(args: &[String]) -> Result<()> {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["list"] => {
            for (n, task) in (1..).zip(&TASKS) {
                eprintln!("{n}. {}", task.prompt);
            }
            Ok(())
        }
        ["setup", n, dir] => setup(&workspace_root(), task(n)?, Path::new(dir)),
        ["check", n, dir] => check::run(&workspace_root(), task(n)?, Path::new(dir)),
        _ => bail!(USAGE),
    }
}

fn task(number: &str) -> Result<&'static Task> {
    number
        .parse::<usize>()
        .ok()
        .and_then(|n| TASKS.get(n.checked_sub(1)?))
        .with_context(|| format!("no task {number:?}; the tasks are 1 to {}", TASKS.len()))
}

/// Writes `<dir>/PROMPT.md` and the starting project in `<dir>/plugin`.
fn setup(root: &Path, task: &Task, dir: &Path) -> Result<()> {
    ensure!(
        fs::read_dir(dir).map_or(true, |mut d| d.next().is_none()),
        "{} is not empty; each run starts in a clean folder",
        dir.display()
    );
    fs::create_dir_all(dir)?;
    cargo_orewyn::build(root)?;
    let template = match task.start {
        Start::Foundation => "foundation",
        Start::Extension | Start::WrongScope => "extension",
    };
    let out = cargo_orewyn::run(root, dir, &["new", "plugin", "--template", template])?;
    ensure!(
        out.status.success(),
        "cargo orewyn new failed:\n{}",
        cargo_orewyn::text(&out)
    );
    if task.start == Start::WrongScope {
        // The broken example takes the place of the template; the skills stay.
        let plugin = dir.join("plugin");
        for folder in ["src", "tests"] {
            fs::remove_dir_all(plugin.join(folder))?;
        }
        cargo_orewyn::copy_wrong_scope(root, &plugin)?;
    }
    fs::write(dir.join("PROMPT.md"), format!("{}\n", task.prompt))?;
    eprintln!(
        "start the agent in {0}/plugin, give it {0}/PROMPT.md, then run\n  cargo xtask skill-eval check <task> {0}",
        dir.display()
    );
    Ok(())
}
