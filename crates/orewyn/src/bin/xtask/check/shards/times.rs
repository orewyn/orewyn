//! How long the tests take, for the plan of the shards. `.config/test-times.toml`
//! holds the times of a run on GitHub. It only balances: a test that it does not
//! know runs like any other.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

const FILE: &str = ".config/test-times.toml";
/// What a test takes whose module is not in the file, in milliseconds. A quicker
/// module is left out of the file.
const UNKNOWN: u64 = 500;
/// A test this slow gets a line of its own when it is far from its module.
const SLOW: u64 = 20_000;

/// Milliseconds by `<binary> <module>` and by `<binary> <test>`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Times {
    modules: BTreeMap<String, u64>,
    tests: BTreeMap<String, u64>,
}

impl Times {
    pub(super) fn read(root: &Path) -> Result<Self> {
        let text =
            fs::read_to_string(root.join(FILE)).with_context(|| format!("reading {FILE}"))?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self> {
        let doc: toml::Table = toml::from_str(text).with_context(|| format!("parsing {FILE}"))?;
        let table = |key: &str| -> BTreeMap<String, u64> {
            let table = doc.get(key).and_then(toml::Value::as_table);
            table
                .into_iter()
                .flatten()
                .filter_map(|(name, time)| {
                    let time = time.as_integer().and_then(|t| u64::try_from(t).ok());
                    Some((name.clone(), time?))
                })
                .collect()
        };
        Ok(Self {
            modules: table("modules"),
            tests: table("tests"),
        })
    }

    /// The milliseconds that a test is expected to take.
    pub(super) fn of(&self, binary: &str, test: &str) -> u64 {
        let own = self.tests.get(&format!("{binary} {test}"));
        let module = || self.modules.get(&module(binary, test));
        own.or_else(module).copied().unwrap_or(UNKNOWN)
    }

    /// The times of the tests that passed in the log of a run.
    fn from_log(log: &str) -> Self {
        let mut modules: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
        for (binary, test, time) in log.lines().filter_map(passed) {
            let module = modules.entry(module(&binary, &test)).or_default();
            module.push((format!("{binary} {test}"), time));
        }
        let mut times = Self::default();
        for (module, tests) in modules {
            let mean = |tests: &[&(String, u64)]| {
                let count = u64::try_from(tests.len()).unwrap_or(u64::MAX).max(1);
                tests.iter().map(|test| test.1).sum::<u64>() / count
            };
            let all = mean(&tests.iter().collect::<Vec<_>>());
            let (slow, others): (Vec<_>, Vec<_>) = tests
                .iter()
                .partition(|(_, time)| *time >= SLOW && *time > all.saturating_mul(2));
            let others = mean(&others);
            if others >= UNKNOWN {
                times.modules.insert(module, others);
            }
            times.tests.extend(slow.into_iter().cloned());
        }
        times
    }

    fn to_toml(&self) -> String {
        let mut text =
            "# Milliseconds that tests take on GitHub, to balance the shards of the tests.\n\
             # `cargo xtask test-times <run>` writes this from a run of every test.\n"
                .to_owned();
        for (title, table) in [("modules", &self.modules), ("tests", &self.tests)] {
            let _ = write!(text, "\n[{title}]\n");
            for (name, time) in table {
                let _ = writeln!(text, "\"{name}\" = {time}");
            }
        }
        text
    }
}

/// The binary and the outermost module of a test.
fn module(binary: &str, test: &str) -> String {
    let module = test.split_once("::").map_or("", |(module, _)| module);
    format!("{binary} {module}")
}

/// The binary, name and milliseconds of a line such as
/// `PASS [   1.250s] (3/850) orewyn::it chat::a_message_arrives`.
fn passed(line: &str) -> Option<(String, String, u64)> {
    let mut plain = String::new();
    for (at, part) in line.split('\u{1b}').enumerate() {
        // A colour ends with an `m`.
        plain.push_str(if at == 0 {
            part
        } else {
            part.split_once('m')?.1
        });
    }
    let (_, rest) = plain.split_once("PASS [")?;
    let (time, rest) = rest.split_once("s]")?;
    let (seconds, thousandths) = time.trim().split_once('.')?;
    let time = seconds.parse::<u64>().ok()? * 1000 + thousandths.parse::<u64>().ok()?;
    // The count can hold spaces: `(  3/850)`.
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix('(')
        .map_or(Some(rest), |r| Some(r.split_once(')')?.1))?;
    let mut words = rest.split_whitespace();
    Some((words.next()?.to_owned(), words.next()?.to_owned(), time))
}

/// `cargo xtask test-times <run>`: writes the file from the logs of a run of the
/// check on GitHub that ran every test.
pub(crate) fn record(args: &[String]) -> Result<()> {
    let run = args
        .first()
        .context("usage: cargo xtask test-times <run id>")?;
    let jobs = format!("repos/{{owner}}/{{repo}}/actions/runs/{run}/jobs?per_page=100");
    let ran = ".jobs[] | select(.conclusion != \"skipped\") | .id";
    let mut log = String::new();
    for job in gh(&[&jobs, "--jq", ran])?.lines() {
        log.push_str(&gh(&[&format!(
            "repos/{{owner}}/{{repo}}/actions/jobs/{job}/logs"
        )])?);
    }
    let times = Times::from_log(&log);
    ensure!(!times.modules.is_empty(), "no test passed in run {run}");
    fs::write(crate::workspace_root().join(FILE), times.to_toml())?;
    Ok(())
}

fn gh(args: &[&str]) -> Result<String> {
    let output = Command::new("gh").arg("api").args(args).output()?;
    ensure!(output.status.success(), "gh api {} failed", args.join(" "));
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2026Z \u{1b}[32;1m        PASS\u{1b}[0m [   2.000s] (\u{1b}[1m  1/850\u{1b}[0m) \u{1b}[35;1morewyn::it\u{1b}[0m \u{1b}[36mchat::\u{1b}[0m\u{1b}[34;1ma\u{1b}[0m
2026Z         PASS [   4.000s] (  2/850) orewyn::it chat::b
2026Z         PASS [  90.125s] (  3/850) orewyn::it chat::slow
2026Z         FAIL [  70.000s] (  4/850) orewyn::it chat::broken
2026Z         PASS [   0.004s] (  5/850) orewyn-model tiny::a";

    #[test]
    fn a_log_gives_the_mean_of_a_module_and_its_slow_tests() {
        let times = Times::from_log(LOG);
        assert_eq!(times.of("orewyn::it", "chat::new"), 3000);
        assert_eq!(times.of("orewyn::it", "chat::slow"), 90_125);
        assert_eq!(times.of("orewyn-model", "tiny::a"), UNKNOWN);
    }

    #[test]
    fn the_file_reads_back_as_it_was_written() {
        let times = Times::from_log(LOG);
        assert_eq!(Times::parse(&times.to_toml()).unwrap(), times);
    }

    #[test]
    fn the_file_of_the_repository_is_read() {
        let times = Times::read(&crate::workspace_root()).unwrap();
        assert!(!times.modules.is_empty());
    }
}
