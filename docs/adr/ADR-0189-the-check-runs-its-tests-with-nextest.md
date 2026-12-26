# ADR-0189. Tests run with nextest, from one binary per crate

## Context

Running test binaries one after another is slow, and every separate test binary and plugin build costs much disk and compile time.

## Decision

- nextest runs the tests and `cargo test --doc` the doc tests. `cargo xtask check` stops with the install command when nextest is missing.
- The integration tests of a crate are modules of one binary, `tests/it/`. Only a test with its own global allocator, and trybuild, keep a binary. `cargo xtask check` enforces this, and that `tests/it/` holds no file that is not compiled.
- Every plugin build outside the workspace uses one target folder, `target/nested`, without debug info and incremental state.
- Those crates lock the workspace's versions: generated copies get the root `Cargo.lock`, committed lock files must agree with it, and `cargo xtask sync-locks` makes them.
- The compiler of plugin components (Cranelift) is built with optimisation in the dev profile (`.cargo/config.toml`).

## Consequences

- A developer installs nextest once.
- A change to `Cargo.lock` is followed by `cargo xtask sync-locks`.
- Each test runs in its own process, so a test cannot depend on another of its file.
- Tests run at the same time. A test that measures takes more of the machine in `.config/nextest.toml`; one that fails only under load is a bug.
