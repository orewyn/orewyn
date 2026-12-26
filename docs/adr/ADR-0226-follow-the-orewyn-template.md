# ADR-0226. Follow the orewyn template

## Context

The checks, hooks, lints and layout of several Rust repositories drift apart when each keeps its own copy.

## Decision

- This repository follows the `core` kind of the orewyn/template copier template. `.copier-answers.yml` records the template version, and `copier update` brings later changes.
- Shared code of `xtask` has the file names and, where nothing here needs more, the content of the template. What is specific to orewyn stays here.
- Every external dependency is stated in `[workspace.dependencies]`.
- The template's starter crate test and its record of checks in git hooks are not taken: [ADR-0013](ADR-0013-pre-commit-checks-instead-of-ci.md) and [ADR-0197](ADR-0197-check-what-changed-and-watch-main.md) hold the same decision.

## Consequences

An update can conflict where this repository differs, and the conflict is resolved in favour of the stricter rule.
