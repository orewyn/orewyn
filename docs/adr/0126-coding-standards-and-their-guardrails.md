# 0126. Coding standards and their guardrails

Status: accepted

## Context

The owner asked for the best code possible throughout the project, with deterministic guardrails where possible and clearly defined coding standards.

A review of the workspace found that the rules of [principles.md](../design/principles.md) were mostly held by lints, but that some were held only by prose and had drifted:

- 17 hand-written `#[allow]` attributes had no reason, although the principles require one.
- `orewyn-guest` and `orewyn-sdk` state their own lint tables, because their generated bindings contain unsafe code. `orewyn-sdk`'s table had already lost `print_stdout`.
- The `clippy.toml` of `orewyn-kernel` and `orewyn-host` replace the root file and say "keep it equal to the root" in a comment.
- The lint set said nothing about memory and little about efficiency.

About 110 candidate lints were measured against the code. Those with no hits, or with a handful of real findings, cost little to adopt. Those with hundreds of hits would stall every other thread.

## Decision

- [docs/design/coding-standards.md](../design/coding-standards.md) is the list of coding rules. Each rule names the check that enforces it, or is marked **review**. The order of preference for a new rule is: the type system, a lint, a `cargo xtask check` step, a test, prose.
- The workspace lint table gains about 50 lints in five groups: lint exceptions need a reason, memory, efficiency, correctness, and idiom. The list is in the root `Cargo.toml`. Clippy's `restriction` group is never enabled as a whole; each lint is chosen.
- `cargo xtask check` has a new step, "coding standards". It fails when a workspace member does not inherit the workspace lints, when the table of `orewyn-guest` or `orewyn-sdk` differs from the workspace's in anything but the lints it must change, and when a crate's own `clippy.toml` leaves out a line of the root file.
- The same step fails when two workspace manifests ask for different versions of one external dependency, and when an ADR file is not named `NNNN-title.md` or shares its number with another. Threads that worked at the same time had each taken 0119 and 0122; the later file of each pair is now 0130 and 0131.
- Generated code stays exempt, and its generator writes the exemption with a reason. The module of wit-bindgen output allows `clippy::restriction`.
- Lints that were measured and wanted but have many hits are listed in the standards under "Not enforced yet", each with its count and its way in. They are turned on one crate at a time.

## Consequences

- A branch that rebases onto this change can fail clippy where it passed before. The usual causes are an `#[allow]` without `reason`, `.clone()` on an `Arc` (write `Arc::clone(&x)`), an `as` cast to a trait object (use a typed binding), and a function call inside `unwrap_or` or `map_or` (use the `_else` form).
- A new lint is added in one place and reaches every crate, including the two that cannot inherit it.
- The standards file must change in the same commit as a lint or a check.
- A thread that adds an ADR takes the next free number when it commits, and renumbers when the check finds a clash after a rebase. Replaced by [ADR i0473](i0473-adr-numbers-come-from-issues.md).
- Dependency versions are still repeated in each manifest. Moving them to `[workspace.dependencies]` is the upgrade path.
- `plugins/`, `templates/` and `fuzz/` are separate workspaces and are not yet held to this table.
