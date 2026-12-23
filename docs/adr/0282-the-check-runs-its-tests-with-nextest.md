# 0282. The check runs its tests with nextest, from one binary per crate

Status: accepted

## Context

A `cargo xtask check` from a clean checkout on a 4-core machine needed more than 60 GB, so it failed on full disks, after 45 minutes and before its last step. A whole run would have taken about 55 minutes. The time went to:

- Running the tests, 19 minutes: `cargo test` runs one test binary after the other, over 200 of them, and many tests mostly wait.
- Building the plugin crates, 15 minutes: templates, example plugins and skill examples each resolved their own dependency versions, into three target folders, so the engine was compiled again and again, with full debug info.
- Building the tests, 5 minutes and 32 GB: every file at the top of `tests/` is a program linked with all its dependencies, and `loam-server` had 79.

## Decision

Nothing that was checked is checked less. The change is in how it is built and run:

- [nextest](https://nexte.st) runs the tests, every binary at once, and `cargo test --doc` the doc tests. The check stops at once with the install command when nextest is missing.
- The integration tests of a crate are modules of one binary, `tests/it/`. Only a test with its own global allocator, and trybuild, keep a binary. The step "coding standards" enforces it, and that `tests/it/` holds no file that is not compiled.
- Every plugin build outside the workspace uses one target folder, `target/nested`, without debug info and incremental state.
- Those crates lock the workspace's versions: generated copies get the root `Cargo.lock`, committed lock files must agree with it, and `cargo xtask sync-locks` makes them.
- The compiler of plugin components (Cranelift) is built with optimisation in the dev profile (`.cargo/config.toml`), which halves the time of a test that loads a plugin.

## Consequences

- The same run takes 35 minutes and 17 GB. Of that, the tests take 10 minutes (compiling included), the bench gate 11 (7 of them its release build) and the templates 6.
- A developer installs nextest once.
- A change to `Cargo.lock` is followed by `cargo xtask sync-locks`.
- A test that depends on another test of its file running in the same process no longer works: nextest gives each test its own process.
- The tests run at the same time as each other. A test that measures takes more of the machine in `.config/nextest.toml`; one that fails only under load is a bug to fix.
- Select tests with `cargo test -p <crate> --test it <module>`.
