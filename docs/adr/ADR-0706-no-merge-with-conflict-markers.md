# ADR-0706. A file with conflict markers is refused before a merge

## Context

A pull request was merged with three blocks of conflict markers in a Rust file, and main did not compile. The merge built only `xtask`, and a commit with `--no-verify` skips the hooks.

## Decision

`cargo xtask check` refuses a tracked file with a line that starts with `<<<<<<<`, `|||||||` or `>>>>>>>`. `cargo xtask merge` refuses a pull request when a file that it changes has such a line. A line of `=` alone is not a marker, because it also underlines a heading.

## Consequences

- No file may show a marker at the start of a line. A test writes one inside a string.
- The merge does not read a file that the pull request leaves alone, so a main with markers does not hold the fix.
- A merge made without `cargo xtask merge` is not guarded.
