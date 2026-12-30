# ADR-3469. A release each week, for Linux, Windows and macOS

## Context

Users need programs that they can run without a build, on the system that they have. [ADR-2621](ADR-2621-releases-support-linux-on-x86-64-and-arm64.md) gives a release programs for Linux only and has the full test suite pass on both of its platforms before each release. A person who picks versions, or a commit title that implies them, differs from what the labels of the pull requests say.

## Decision

- A workflow makes a GitHub release each Friday at 01:00 in London, and by hand, of the newest commit of main whose full sweep passed.
- The labels of the merged pull requests decide the version. In v0, `breaking` raises the minor version and every other change the patch version. After v1, `breaking` raises the major version, `feature` the minor version and every other change the patch version. Only a file `VERSION` that holds `1` makes v1.0.0.
- The notes are the titles of the commits, with links to their pull requests.
- A release has `orewyn` and `cargo-orewyn` for Linux, Windows and macOS, each on x86-64 and ARM64. This replaces the list of ADR-2621.
- Linux on x86-64 and ARM64 stay the supported platforms. The programs for Windows and macOS come without a promise.
- The full suite runs on x86-64 Linux before a release. On ARM64 Linux and on Windows the instance is only started. No job uses a macOS runner, so nothing starts the programs for macOS.
- The files are not signed. `SHA256SUMS` holds their checksums.

## Consequences

- On Windows the instance does not check who can read its secrets or write to its cache of compiled plugins. An admin there must limit the folder of the instance to its user.
- macOS and Windows warn of an unsigned program that a browser downloaded.
- A bug that only ARM64, Windows or macOS has can be in a release.
- A pull request that breaks users and has no label `breaking` raises only the patch version.
- main never holds the version of a release.
