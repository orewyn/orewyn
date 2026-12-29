//! The GitHub Actions workflows and their composite actions, read as text.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn github(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github")
        .join(path)
}

fn workflow(name: &str) -> String {
    std::fs::read_to_string(github(&format!("workflows/{name}.yml"))).unwrap()
}

fn action(name: &str) -> String {
    std::fs::read_to_string(github(&format!("actions/{name}/action.yml"))).unwrap()
}

/// What `needed-jobs.sh` answers for changed paths: Lint, the tests, the examples.
fn needed(event: &str, paths: &[&str]) -> [bool; 3] {
    let mut script = Command::new("sh")
        .arg(github("scripts/needed-jobs.sh"))
        .arg(event)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let paths = paths.iter().map(|path| format!("{path}\n"));
    let mut input = script.stdin.take().unwrap();
    input
        .write_all(paths.collect::<String>().as_bytes())
        .unwrap();
    drop(input);
    let output = script.wait_with_output().unwrap();
    assert!(output.status.success());
    let output = String::from_utf8(output.stdout).unwrap();
    ["lint", "tests", "examples"].map(|job| {
        let (_, answer) = output.split_once(&format!("{job}=")).unwrap();
        answer.starts_with("true\n")
    })
}

/// The pull request ran what reads its documents, so the queue and main run nothing.
#[test]
fn a_change_without_code_needs_no_job_after_its_pull_request() {
    let documents = ["README.md", "docs/guides/run.md", "docs/brand/mark.svg"];
    assert_eq!(needed("pull_request", &documents), [true, true, true]);
    assert_eq!(needed("merge_group", &documents), [false, false, false]);
    assert_eq!(needed("push", &documents), [false, false, false]);
    assert_eq!(needed("schedule", &documents), [true, true, true]);

    let adr = ["docs/adr/ADR-1-a.md"];
    assert_eq!(needed("pull_request", &adr), [true, false, false]);
}

/// One file of code among documents is a change of code.
#[test]
fn a_change_of_code_needs_every_test_in_the_queue() {
    let code = ["README.md", "crates/orewyn/tests/it/chat.rs"];
    assert_eq!(needed("merge_group", &code), [true, true, true]);
    assert_eq!(needed("push", &code), [true, true, true]);
    let test = &code[1..];
    assert_eq!(needed("pull_request", test), [true, true, false]);
}

/// A pull request runs the tests that its change can break, and the merge queue
/// every test. Both wait for `Result`, which counts a skipped job only when the
/// gate or the plan of the shards says that it had nothing to do.
#[test]
fn a_pull_request_runs_its_tests_and_the_full_sweep_every_test() {
    let sweep = workflow("full-sweep");
    assert!(sweep.contains("\n  merge_group:\n    types: [checks_requested]\n"));
    assert!(sweep.contains("\n  schedule:\n"));
    let changed = "if [ \"$GITHUB_EVENT_NAME\" = pull_request ]; then scope=(--changed); fi\n";
    assert!(action("build-tests").contains(changed));
    assert!(action("lint").contains("pull_request | merge_group) scope=(--changed)"));
    for file in ["ci", "full-sweep"] {
        let file = workflow(file);
        let (_, result) = file.split_once("\n  result:\n    name: Result\n").unwrap();
        assert!(result.starts_with("    if: ${{ always() && "));
        assert!(result.contains("needs: [gate, lint, build, plugins, test, cargo, examples]\n"));
        assert!(result.contains("needs: ${{ toJSON(needs) }}\n"));
    }
    let result = action("result");
    for rule in [
        ".gate == \"success\"\n",
        "$needs.lint == \"false\" or .lint == \"success\"",
        "$needs.tests == \"false\" or (.build == \"success\" and .plugins == \"success\"",
        ".test == \"success\" or $shards == \"[]\"",
        "and .cargo == \"success\"",
        "$needs.examples == \"false\" or .examples == \"success\"",
    ] {
        assert!(result.contains(rule), "{rule}");
    }
}

/// Beside the build of the tests the plugins take half its processors, so they
/// build in a job of their own, and a shard waits for both.
#[test]
fn the_plugins_build_in_a_job_of_their_own() {
    assert!(action("build-tests").contains("--plugins-elsewhere"));
    assert!(action("build-plugins").contains("run: cargo xtask plugins\n"));
    let shard = action("run-shard");
    for artifact in ["tests", "plugins"] {
        assert!(shard.contains(&format!("name: {artifact}\n")));
    }
    for file in ["ci", "full-sweep"] {
        let file = workflow(file);
        assert!(file.contains("uses: $/.github/actions/build-plugins\n"));
        assert!(file.contains("needs: [gate, build, plugins]\n"));
    }
}

/// No shard runs the tests that run cargo, so both workflows run them in a job,
/// and main compiles for them what that job starts from.
#[test]
fn the_tests_that_run_cargo_run_in_a_job_of_their_own() {
    let command = "run: cargo xtask shards --cargo-tests\n";
    assert!(action("run-cargo-tests").contains(command));
    assert!(workflow("main").contains(command));
    for file in ["ci", "full-sweep"] {
        assert!(workflow(file).contains("uses: $/.github/actions/run-cargo-tests\n"));
    }
}

/// A stacked pull request goes to another branch. Each job that asks what changed
/// compares with that branch, or it would judge the pull requests below too.
#[test]
fn a_stacked_pull_request_is_checked_for_its_own_change() {
    assert!(!workflow("ci").contains("  pull_request:\n    branches:"));
    let base = "run: git update-ref refs/remotes/origin/main HEAD^1\n";
    assert!(action("prepare").contains(base));
    let histories = [
        ("lint", "history: \"true\"\n"),
        (
            "build-tests",
            "history: ${{ github.event_name == 'pull_request' }}\n",
        ),
    ];
    for (name, history) in histories {
        let action = action(name);
        let (before, _) = action.split_once("--changed").unwrap();
        assert!(before.contains(history), "{name}");
    }
}

/// A replaced group's run holds runners until something cancels it. The runs
/// are listed before the branches, so a group that starts in between is kept.
#[test]
fn the_runs_of_a_replaced_queue_group_are_ended() {
    for file in ["full-sweep", "main"] {
        assert!(workflow(file).contains("uses: $/.github/actions/end-replaced-runs\n"));
    }
    let end = action("end-replaced-runs");
    let runs = end.find("actions/runs?event=merge_group").unwrap();
    let branches = end.find("matching-refs/heads/gh-readonly-queue").unwrap();
    assert!(runs < branches);
    assert!(end.find("/force-cancel").unwrap() > branches);
}

/// A draft runs no job. `Result` still runs and fails there, because a skipped
/// job would count as passed for that commit.
#[test]
fn a_draft_runs_no_check_and_does_not_pass() {
    let ci = workflow("ci");
    assert!(ci.contains("ready_for_review, converted_to_draft, closed]\n"));
    assert_eq!(ci.matches("!github.event.pull_request.draft\n").count(), 1);
}

/// A change whose `Lint` failed ends its tests. `Result` runs in a cancelled run
/// because of `always()`, and must not wait for the job that cancels.
#[test]
fn a_change_that_fails_the_lints_stops_its_tests() {
    for (file, failed) in [
        ("ci", "if: failure()\n"),
        (
            "full-sweep",
            "if: ${{ failure() && github.event_name == 'merge_group' }}\n",
        ),
    ] {
        let file = workflow(file);
        let stop = file.split("\n  stop:\n").nth(1).unwrap();
        let stop = stop.split("\n\n").next().unwrap();
        assert!(stop.contains("needs: lint\n"));
        assert!(stop.contains(failed));
        assert!(stop.contains("/actions/runs/$GITHUB_RUN_ID/cancel"));
        assert!(!stop.contains("uses:"), "it can write, so it runs no code");
    }
}

/// GitHub keeps 10 GB of caches and drops the least recently used. The builds
/// of main do not fit twice, so the recordings are restored right before a build
/// is saved: an older build then goes first.
#[test]
fn a_build_is_saved_only_after_the_recordings_were_used() {
    let save = action("save-build");
    let steps: Vec<&str> = save.split("\n    - ").collect();
    let [.., used, saved] = steps.as_slice() else {
        panic!("save-build has two steps or more");
    };
    assert!(saved.contains("actions/cache/save@"));
    assert!(used.contains("actions/cache/restore@"));
    assert!(used.contains("key: ${{ inputs.recordings }}\n"));
    // A download, not a mere lookup, surely counts as a use.
    assert!(!used.contains("lookup-only"));
    assert_eq!(workflow("main").matches("actions/save-build\n").count(), 2);
}

/// The paths are part of the name of a cache, so a build that is saved with
/// others than it is restored with is never found.
#[test]
fn a_build_is_restored_with_the_paths_it_was_saved_with() {
    let paths = |text: &str| -> Vec<String> {
        let lists = text.split("path: |\n").skip(1);
        lists
            .map(|list| {
                let lines = list.lines().map(str::trim);
                lines
                    .take_while(|line| line.starts_with('~') || line.contains("target"))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            // The other lists, such as that of the compiler, are not the build's.
            .filter(|list| list.contains("target"))
            .collect()
    };
    let restored = paths(&action("prepare"));
    let saved = paths(&action("save-build"));
    assert_eq!((restored.len(), saved.len()), (1, 2));
    assert!(restored[0].ends_with("target\ntest/plugins/target"));
    assert!(saved.iter().all(|list| *list == restored[0]));
}
