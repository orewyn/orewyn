# ADR-0097. Coding rules are listed in one place and enforced by checks

## Context

Rules held only by prose drift, and some crates cannot inherit the workspace lints.

## Decision

- `docs/design/coding-standards.md` lists the coding rules. Each rule names the check that enforces it or is marked **review**. For a new rule, prefer in this order: the type system, a lint, a `cargo xtask check` step, a test, prose.
- Lints are stated in the workspace lint table. Clippy's `restriction` group is never enabled as a whole; each lint is chosen. An `#[allow]` needs a reason.
- The "coding standards" step of `cargo xtask check` fails when:
  - a member does not inherit the workspace lints;
  - the own table of `orewyn-shared` or `orewyn-sdk` differs from the workspace's in more than the lints it must change;
  - a crate's own `clippy.toml` leaves out a line of the root file;
  - two manifests ask for different versions of one external dependency.
- Generated code is exempt, and its generator writes the exemption with a reason.

## Consequences

A lint is added in one place and reaches every crate. The standards file changes in the same commit as a lint or a check.
