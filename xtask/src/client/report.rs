//! `report.md`: one row for each step, with its result and its screenshot.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::Result;

pub struct Outcome {
    pub step: &'static str,
    /// `None`: the step passed. Otherwise what went wrong.
    pub failure: Option<String>,
}

pub fn write(out: &Path, outcomes: &[Outcome]) -> Result<()> {
    let mut text =
        String::from("# Client check\n\n| Step | Result | Screenshot |\n|---|---|---|\n");
    for outcome in outcomes {
        let result = outcome.failure.as_ref().map_or_else(
            || "pass".to_owned(),
            |why| format!("**bug**: {}", why.replace('|', "\\|").replace('\n', " ")),
        );
        writeln!(text, "| {0} | {result} | ![{0}]({0}.png) |", outcome.step)?;
    }
    fs::write(out.join("report.md"), text)?;
    Ok(())
}
