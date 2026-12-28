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
    assert!(workflow.contains("- if: github.event_name == 'merge_group'\n"));
    assert!(workflow.contains("pull_request | merge_group) scope=(--changed)"));
    // The tests of a group are split, and each part runs.
    assert!(workflow.contains("github.event_name == 'merge_group' && '[1, 2, 3, 4]'"));
    assert!(workflow.contains("OREWYN_SHARD=\"$SHARD/4\" cargo xtask check --changed --tests"));
    // Only a pull request passes without the tests.
    assert!(workflow.contains(
        "(.changed == \"success\" or $tests == \"false\"\n                or $event == \"pull_request\")"
    ));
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
    assert_eq!(
        saves, 2,
        "the jobs Lint and Tests of the change save a build"
    );
}
