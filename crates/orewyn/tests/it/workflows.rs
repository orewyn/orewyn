//! The GitHub Actions workflows, read as text.

use std::path::PathBuf;

fn check_workflow() -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    std::fs::read_to_string(file).unwrap()
}

/// The merge queue waits for `Result`. Pull requests run no tests, so a group
/// whose run only builds them would merge untested.
#[test]
fn the_merge_queue_runs_the_checks_of_a_pull_request() {
    let workflow = check_workflow();
    assert!(workflow.contains("\n  merge_group:\n    types: [checks_requested]\n"));
    assert!(workflow.contains("= merge_group ]; then scope=(--changed); fi\n"));
    assert!(workflow.contains("pull_request | merge_group) scope=(--changed)"));
    // Only a pull request passes without the tests. A job that was skipped counts
    // only when the gate or the plan of the shards says that it had nothing to do.
    let (_, result) = workflow.split_once("\n  result:\n").unwrap();
    assert!(result.contains("needs: [gate, lint, build, test, examples]\n"));
    for rule in [
        "$event == \"pull_request\" or (",
        "$needs.tests == \"false\" or (.build == \"success\"",
        ".test == \"success\" or $shards == \"[]\"",
        "$needs.examples == \"false\" or .examples == \"success\"",
    ] {
        assert!(result.contains(rule), "{rule}");
    }
}

/// A replaced group's run holds runners until something cancels it. The runs
/// are listed before the branches, so a group that starts in between is kept.
#[test]
fn the_runs_of_a_replaced_queue_group_are_ended() {
    let workflow = check_workflow();
    let (_, sweep) = workflow.split_once("\n  sweep:\n").unwrap();
    let runs = sweep.find("actions/runs?event=merge_group").unwrap();
    let branches = sweep.find("matching-refs/heads/gh-readonly-queue").unwrap();
    assert!(runs < branches);
    assert!(sweep.find("/force-cancel").unwrap() > branches);
}

/// A draft runs no job. `Result` still runs and fails there, because a skipped
/// job would count as passed for that commit.
#[test]
fn a_draft_runs_no_check_and_does_not_pass() {
    let workflow = check_workflow();
    assert!(workflow.contains("ready_for_review, converted_to_draft, closed]\n"));
    assert!(workflow.contains("!github.event.pull_request.draft))\n"));
    assert!(workflow.contains("name: Result\n    if: ${{ always() && "));
    assert!(!workflow.contains("if: ${{ always() && !github.event.pull_request.draft"));
}

/// A group whose `Lint` failed ends its tests. `Result` runs in a cancelled run
/// because of `always()`, and must not wait for the job that cancels.
#[test]
fn a_group_that_fails_the_lints_stops_its_tests() {
    let workflow = check_workflow();
    let stop = workflow.split("\n  stop:\n").nth(1).unwrap();
    let stop = stop.split("\n\n").next().unwrap();
    assert!(stop.contains("needs: lint\n"));
    assert!(stop.contains("if: ${{ failure() && github.event_name == 'merge_group' }}\n"));
    assert!(stop.contains("/actions/runs/$GITHUB_RUN_ID/cancel"));
    assert!(
        !stop.contains("checkout"),
        "it can write, so it runs no code"
    );
    assert!(
        workflow.contains("needs: [gate, lint, build, test, examples]\n    runs-on: ubuntu-slim")
    );
}

/// GitHub keeps 10 GB of caches and drops the least recently used. The builds
/// of main do not fit twice, so each job that saves one restores the recordings
/// right before: an older build then goes first.
#[test]
fn a_build_is_saved_only_after_the_recordings_were_used() {
    let workflow = check_workflow();
    let steps: Vec<&str> = workflow.split("\n      - ").collect();
    let mut saves = 0;
    for pair in steps.windows(2) {
        let [before, step] = pair else { continue };
        if !step.contains("actions/cache/save@") || !step.contains("env.BUILT_PATHS") {
            continue;
        }
        saves += 1;
        assert!(
            before.contains("actions/cache/restore@")
                && before.contains("key: ${{ needs.gate.outputs.key }}\n")
                && before.contains("path: ${{ env.DATA_PATHS }}")
                // A download, not a mere lookup, surely counts as a use.
                && !before.contains("lookup-only"),
            "the step before a save of a build does not restore the recordings:\n{step}"
        );
    }
    assert_eq!(saves, 2, "the jobs Lint and Build the tests save a build");
}
