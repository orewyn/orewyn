//! `cargo xtask shards`: the tests of a change, built once and split over
//! runners. It writes the built tests and one test filter for each runner into a
//! folder, for the jobs of a pull request, the merge queue and the nightly run
//! ([ADR-2654](../../docs/adr/ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md)).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use anyhow::{Context, Result, anyhow, ensure};
use serde_json::Value;

use super::affected::{self, Selection, Step};
use super::{cargo, suite};
use crate::{flag_value, workspace_root};
use plan::{Scope, Test};
use times::Times;

mod plan;
pub(crate) mod times;

const USAGE: &str = "usage: cargo xtask shards [--changed] [--plugins-elsewhere] --out <folder>
       cargo xtask shards --cargo-tests";

/// It calls the compiler, so it has a job of its own.
const COMPILE_FAIL: &str = "binary(compile_fail)";

/// The tests that run cargo. They share a job that starts from what main built
/// for them, instead of compiling it in each shard
/// ([ADR-2715](../../docs/adr/ADR-2715-the-tests-that-run-cargo-have-a-job-of-their-own.md)).
const CARGO_TESTS: &str = "(binary_id(orewyn::it) & test(/^cargo_orewyn::/)) | \
    (binary_id(orewyn-shared::it) & test(/^world::guest_build::/))";

/// `cargo xtask shards [--changed] [--plugins-elsewhere] --out <folder>`: writes
/// `matrix`, the numbers of the shards as JSON, and for each a file with its
/// filter. A few quick tests run here instead, and the matrix is empty. With
/// `--plugins-elsewhere` another job builds the plugins for the shards
/// ([ADR-2793](../../docs/adr/ADR-2793-the-test-plugins-build-in-a-job-of-their-own.md)).
/// `--cargo-tests` instead runs the tests that no shard runs because they run
/// cargo.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    if args.iter().any(|a| a == "--cargo-tests") {
        let workspace = ["--workspace".to_owned()];
        let run = nextest(&["run"], &workspace, &["-E", CARGO_TESTS]);
        return cargo(&root, "tests that run cargo", &run);
    }
    let out = PathBuf::from(flag_value(args, "--out").context(USAGE)?);
    fs::create_dir_all(&out)?;
    let (scope, planned) = if args.iter().any(|a| a == "--changed") {
        (affected::since_main(&root)?, Scope::Changed)
    } else {
        (Selection::full(), Scope::Every)
    };
    let shards = match selected(&scope) {
        Some((targets, filter)) => {
            suite::tools_installed(&root)?;
            let plugins = scope.steps.contains(&Step::Plugins);
            let elsewhere = args.iter().any(|a| a == "--plugins-elsewhere");
            build(&root, &targets, plugins && !elsewhere)?;
            split(
                &root,
                &targets,
                &filter,
                planned,
                plugins && elsewhere,
                &out,
            )?
        }
        None => 0,
    };
    let numbers: Vec<usize> = (1..=shards).collect();
    fs::write(out.join("matrix"), serde_json::to_string(&numbers)?)?;
    Ok(())
}

/// The cargo arguments that build the selected tests, and the filter that picks
/// them. `None` when the change can break no test.
fn selected(scope: &Selection) -> Option<(Vec<String>, String)> {
    let Some(tests) = &scope.tests else {
        let everything = vec!["--workspace".to_owned()];
        return Some((everything, format!("not ({})", elsewhere())));
    };
    let filters: Vec<&str> = tests.filters.iter().map(String::as_str).collect();
    (!filters.is_empty()).then(|| {
        let packages = tests
            .packages
            .iter()
            .map(|name| format!("--package={name}"));
        let targets = packages.chain(tests.targets.iter().cloned()).collect();
        let filter = format!("({}) - ({})", filters.join(" | "), elsewhere());
        (targets, filter)
    })
}

/// The tests that have a job of their own, so no shard runs them.
fn elsewhere() -> String {
    format!("{COMPILE_FAIL} | {CARGO_TESTS}")
}

/// Builds the tests, and beside them the plugins that they load.
fn build(root: &Path, targets: &[String], with_plugins: bool) -> Result<()> {
    let tests = nextest(&["run", "--no-run"], targets, &[]);
    if !with_plugins {
        return cargo(root, "build of the tests", &tests);
    }
    crate::cargo_orewyn::build(root)?;
    thread::scope(|scope| {
        let plugins = scope.spawn(crate::plugins::build_all);
        cargo(root, "build of the tests", &tests)?;
        plugins
            .join()
            .map_err(|_| anyhow!("the build of the plugins panicked"))?
    })
}

/// Plans the shards and writes them, or runs the tests if they are quick. Says
/// how many shards there are. Quick tests run here, so plugins that another job
/// builds for the shards are built here too (`missing_plugins`).
fn split(
    root: &Path,
    targets: &[String],
    filter: &str,
    scope: Scope,
    missing_plugins: bool,
    out: &Path,
) -> Result<usize> {
    let listed = list(root, targets, filter)?;
    let tests = tests(&listed, &Times::read(root)?)?;
    let shards = plan::shards(tests, scope);
    if shards.is_empty() {
        if missing_plugins {
            crate::cargo_orewyn::build(root)?;
            crate::plugins::build_all()?;
        }
        let run = nextest(&["run", "--no-tests=pass"], targets, &["-E", filter]);
        cargo(root, "tests of the change", &run)?;
        return Ok(0);
    }
    for (number, shard) in (1..).zip(&shards) {
        eprintln!("shard {number}: {}", plan::describe(shard));
        fs::write(out.join(format!("shard-{number}")), plan::filter(shard))?;
    }
    let archive = out.join("tests.tar.zst").display().to_string();
    let pack = nextest(&["archive"], targets, &["--archive-file", &archive]);
    cargo(root, "archive of the tests", &pack)?;
    Ok(shards.len())
}

fn nextest<'a>(command: &[&'a str], targets: &'a [String], rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["nextest"];
    args.extend(command);
    args.push("--all-features");
    args.extend(targets.iter().map(String::as_str));
    args.extend(rest);
    args
}

/// What nextest says that `filter` selects.
fn list(root: &Path, targets: &[String], filter: &str) -> Result<Value> {
    let rest = ["-E", filter, "--message-format", "json"];
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(nextest(&["list"], targets, &rest))
        .stderr(Stdio::inherit())
        .output()
        .context("listing the tests")?;
    ensure!(output.status.success(), "cargo nextest list failed");
    serde_json::from_slice(&output.stdout).context("reading the list of nextest")
}

/// The tests of the list that match its filter and are not ignored.
fn tests(list: &Value, times: &Times) -> Result<Vec<Test>> {
    let suites = list.get("rust-suites").and_then(Value::as_object);
    let suites = suites.context("the list of nextest has no suites")?;
    let mut tests = Vec::new();
    for (binary, suite) in suites {
        let cases = suite.get("testcases").and_then(Value::as_object);
        for (name, case) in cases.into_iter().flatten() {
            let matches = case.pointer("/filter-match/status") == Some(&Value::from("matches"));
            if matches && case.get("ignored") != Some(&Value::Bool(true)) {
                tests.push(Test {
                    cost: times.of(binary, name),
                    binary: binary.clone(),
                    name: name.clone(),
                });
            }
        }
    }
    Ok(tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tests_that_match_and_are_not_ignored_are_planned() {
        let case = |status: &str, ignored: bool| serde_json::json!({ "ignored": ignored, "filter-match": { "status": status } });
        let list = serde_json::json!({ "rust-suites": { "orewyn::it": { "testcases": {
            "a::runs": case("matches", false),
            "a::ignored": case("matches", true),
            "a::other": case("mismatch", false),
        } } } });
        let tests = tests(&list, &Times::default()).unwrap();
        let names: Vec<&str> = tests.iter().map(|test| test.name.as_str()).collect();
        assert_eq!(names, ["a::runs"]);
    }

    #[test]
    fn no_shard_runs_a_test_that_has_a_job_of_its_own() {
        let (_, filter) = selected(&Selection::full()).unwrap();
        assert_eq!(filter, format!("not ({COMPILE_FAIL} | {CARGO_TESTS})"));
    }

    #[test]
    fn a_change_without_tests_needs_no_shard_and_an_unknown_one_needs_all() {
        let mut scope = Selection::full();
        let (targets, _) = selected(&scope).unwrap();
        assert_eq!(targets, ["--workspace"]);
        scope.tests = Some(super::super::narrow::Tests::default());
        assert!(selected(&scope).is_none());
    }
}
