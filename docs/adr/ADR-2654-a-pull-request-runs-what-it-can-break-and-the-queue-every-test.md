# ADR-2654. A pull request runs the tests that it can break, and the merge queue every test

## Context

The tests of a change ran only in the merge queue, on one runner ([ADR-0795](ADR-0795-the-merge-queue-runs-the-tests.md)). For `orewyn` they were the tests beside each changed file, without the tests of a crate that depends on a changed one. A breakage of any other test reached main and showed at night. A failing test of the change itself showed only in the queue, where it held up the pull requests behind it.

## Decision

A pull request that is ready runs every test that its change can break. The merge queue runs every test, unless the change is only documents that no test reads. `Result` waits for the tests in both.

`cargo xtask` finds the tests of a change from paths and file text, so a change always selects the same tests:

- A crate whose code changed runs its whole suite, and so does every crate that depends on it. A test plugin counts as a dependency of the crates whose tests load it.
- A changed test file runs the test modules that reach it over any number of helpers. Each test has a process of its own, so a module can break another only through what that one names.
- A changed input, such as a test plugin or a workflow, runs what names it. A test plugin that nothing names runs every suite that loads plugins.
- A path that no rule knows runs every test.

One job builds the tests, and a matrix of jobs runs them:

- A shard gets about five minutes of tests. A runner needs about two minutes before its first test, so shorter shards waste more than they save.
- A run of every test, as in the merge queue, gets at most 20 shards. A pull request gets at most eight, because many run at once and the account has 60 runners.
- The longest test is placed first, each on the shard with the least to do. A test that runs alone on its machine counts for every processor.
- The times are in `.config/test-times.toml`, so the plan does not depend on an earlier run. A test that is not in it still runs.
- Tests that take less than two minutes together run in the job that built them.

The doc tests, the compile errors of the SDK, the templates and the skill examples run in the queue too, and in a pull request that is not only tests or documents. In both, the first failure of a matrix ends the rest of it, and a failure of `Lint` ends the run. The nightly run uses the same jobs, and shows every failure.

This replaces ADR-0795, and changes [ADR-0732](ADR-0732-the-full-suite-runs-nightly.md), [ADR-0348](ADR-0348-test-only-the-changed-files.md) and [ADR-2653](ADR-2653-a-run-that-cannot-merge-ends.md).

## Consequences

- A test that fails on main, or fails now and then, stops every merge until it is fixed.
- The queue holds a pull request to what main holds: nothing that a test covers breaks main unseen.
- The runners are busier than before ADR-0795. When they are all taken, runs wait for each other. Then lower the build concurrency of the queue first: a group behind a failing one is built for nothing.
- The times grow old. That makes the shards uneven, and never leaves a test out.
