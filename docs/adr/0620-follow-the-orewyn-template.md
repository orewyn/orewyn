# 0620. Follow the orewyn template

Status: accepted

## Context

orewyn has several Rust repositories. Their checks, hooks, lints and layout started as copies of this repository and would drift apart. [orewyn/template](https://github.com/orewyn/template) holds the shared part as a [copier](https://copier.readthedocs.io/) template.

## Decision

- This repository follows the template's `core` kind. `.copier-answers.yml` records the template version, and `copier update` brings later changes.
- Shared code of `xtask` has the file names and, where nothing here needs more, the content of the template. What is specific to orewyn stays here: the generated-code, layering, skill and event checks, the slow steps in `crates/orewyn/src/bin/xtask/check/suite.rs`, the choice of crates for `--changed`, and the extra coding standards.
- Every external dependency is stated in `[workspace.dependencies]`, and the workspace members are `crates/*` and `xtask`.
- The template's starter crate test and its ADR 0001 are not taken: this repository has its own tests, and [ADR 0014](0014-pre-commit-checks-instead-of-ci.md) and [ADR 0360](0360-check-what-changed-and-watch-main.md) hold the same decision.

## Consequences

A change that every repository needs is made once, in the template. An update can conflict where this repository differs, and the conflict is resolved in favour of the stricter rule.
