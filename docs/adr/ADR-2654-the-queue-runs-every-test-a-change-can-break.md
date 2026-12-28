# ADR-2654. The queue runs every test that a change can break, in shards

## Context

For `orewyn`, the merge queue ran only the tests beside each changed file, and no test of a crate that depends on a changed one. A breakage of any other test reached main and showed at night. All tests of a change ran on one runner.

## Decision

The merge queue runs every test that a change can break. `cargo xtask` finds them from paths and file text, so a change always selects the same tests:

- A crate whose code changed runs its whole suite, and so does every crate that depends on it. A test plugin counts as a dependency of the crates whose tests load it.
- A changed test file runs the test modules that reach it over any number of helpers. Each test has a process of its own, so a module can break another only through what that one names.
- A changed input, such as a test plugin or a workflow, runs what names it. A test plugin that nothing names runs every suite that loads plugins.
- A path that no rule knows runs every test.

One job builds the tests, and a matrix of jobs runs them:

- A shard gets about five minutes of tests, and there are at most eight shards. A runner needs about two minutes before its first test, five groups build at once, and pull requests need runners too.
- The longest test is placed first, each on the shard with the least to do. A test that runs alone on its machine counts for every processor.
- The times are in `.config/test-times.toml`, so the plan does not depend on an earlier run. A test that is not in it still runs.
- Tests that take less than two minutes together run in the job that built them.

The doc tests, the compile errors of the SDK, the templates and the skill examples run in the queue too, for a change that is not only tests or documents. In the queue the first failure of a matrix ends the rest of it. The nightly run uses the same jobs for every test, and shows every failure.

This changes [ADR-0732](ADR-0732-the-full-suite-runs-nightly.md) and [ADR-0348](ADR-0348-test-only-the-changed-files.md).

## Consequences

- Nearly every change to the code of the instance runs the whole suite, because the integration tests start an instance.
- A test that fails on main, or fails now and then, stops every such merge until it is fixed.
- The times grow old. That makes the shards uneven, and never leaves a test out.
