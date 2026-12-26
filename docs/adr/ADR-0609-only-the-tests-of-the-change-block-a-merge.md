# ADR-0609. Only the lints and the tests of the change block a merge

## Context

The full suite takes the better part of an hour on GitHub's runners, and a pull request needs its answer within five minutes. Compiling took most of the time of the fast checks too, because every run compiled the workspace from nothing. This changes [ADR-0603](ADR-0603-github-actions-check-pull-requests.md).

## Decision

- `Result` waits for `Gate`, `Lint` and `Tests of the change` only. In a pull request, `Lint` is `cargo xtask check --changed --fast`.
- The full suite also runs in each pull request, after the fast jobs passed. It informs and blocks nothing.
- The two fast jobs start from the build of main: main keeps the whole `target` folder, with the compiler's incremental data, in a cache named by its commit. `keep-built.sh` gives each file that is the same as in that commit an old time, so cargo compiles only what the change touches.
- The recordings of the vanilla server have a workflow of their own, `recordings.yml`. No check waits for them.

## Consequences

- A merge can break a test that the change did not touch. The full suite on main finds it.
- Merging a pull request ends its full suite, because main runs the same one next.
- A change to a crate that everything uses, or to the SDK that every test plugin is built on, compiles nearly everything and takes longer than five minutes.
- Each main keeps two large caches, and GitHub drops the oldest above 10 GB for the repository.
