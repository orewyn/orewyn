# ADR-2621. Releases support Linux on x86-64 and ARM64

## Context

A release needs a list of the platforms it has files for and answers for. The checks run on Linux on x86-64 only. On Windows the instance does not check who can read its secrets or who can write to its cache of compiled plugins, which holds machine code that it runs, and only Ctrl-C stops it cleanly.

## Decision

- A release supports `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`. Each has a binary, and one container image covers both.
- The full test suite passes on both platforms before a release. Pull requests and the merge queue run on x86-64 only.
- The binaries link to glibc. There is no musl binary: Wasmtime does not test its musl targets, and the cap on memory arenas is for glibc.
- macOS and Windows build from source for development, without a promise. A release has no binary for them, not even one marked as untested, because admins would run it with the gaps above.

## Consequences

- An admin on Windows uses the container image or WSL.
- A bug that only ARM64 has can reach main and is found before the release.
- A bug that only macOS or Windows has does not block a release.
- A new platform needs a new record, a run of the tests on it, and on Windows the missing file checks and a clean stop.
