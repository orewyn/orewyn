# Milestone: security review

This is the prompt for the security review milestone. It follows the roadmap entry "Security review". Walk the whole fence and mend each gap before the animals find it.

Status: planned on 2026-12-21. The default for permission approval is done ([ADR-0307](../adr/ADR-0307-approve-plugin-permissions-one-by-one.md), [#293](https://github.com/orewyn/orewyn/issues/293)); the findings that the review of 2026-12-22 left open are closed ([ADR-0306](../adr/ADR-0306-limits-the-review-left-open.md), [#291](https://github.com/orewyn/orewyn/issues/291)); the threat model was checked against the code on 2026-12-26 ([#290](https://github.com/orewyn/orewyn/issues/290)); the areas were reviewed on the same day and the findings are fixed, and every fuzz target ran for 10 minutes on 2026-12-27 ([review record](../design/security.md#review-record), [#292](https://github.com/orewyn/orewyn/issues/292)). Done. Not built from "Build for later": `cargo xtask fuzz` does not fail on a target without a seed, and no test fails on a host import without a hostile case. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the security review milestone of orewyn, on top of the operations milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: the platform has been reviewed against its threat model and no known serious issue is open.

Project context:

- Security rules: [security standards](../design/security.md) (the threat model, the rules and their checks, the secure defaults and the review record of 2026-12-22, [ADR-0116](../adr/ADR-0116-security-standards-and-their-guard-rails.md)), [principles](../design/principles.md), [operations](../design/operations.md). Fuzz targets exist for the readers. [SECURITY.md](../../SECURITY.md) exists.

## Can start

- After the operations milestone.

## Scope

In scope:

- The threat model of [security.md](../design/security.md), checked against the code as it is then and extended for the cluster link and the admin interfaces.
- The findings that the review of 2026-12-22 left open: a share of the action queue for each player, a size and rate limit for plugin log lines, a size budget for network NBT, permissions of the plugin cache directory.
- Review of each area, long fuzz runs, `cargo deny`, resource exhaustion tests, the plugin sandbox and permissions.
- The defaults for production: `plugins.approve-all-permissions` becomes false, in a new ADR. A start that refuses a plugin prints the exact config lines that approve it.
- `SECURITY.md` (it exists): the supported versions and the contact for the first release.
- Fix every high and medium finding, each with a test.

Out of scope:

- Plugin signing and a repository (after the stable release).

## Design and rules

- A finding is recorded with severity, proof and fix. Public text does not describe an open flaw.
- A reviewer that did not write the code reads each area.

## Shared and reused code

Reuse:

- Every target in `test/fuzz/fuzz_targets`, and those that the proxy and external instances milestones add; `crates/orewyn/tests/kernel/hostile.rs`; `crates/orewyn/tests/hostile.rs` (the hostile client, to turn into the table); the plugins in `plugins/test`.
- `orewyn-testclient` for the hostile client and the cluster harness of the proxy milestone for a hostile link.
- `deny.toml` for licences and advisories.

Build for later:

- One `cargo xtask fuzz` command that runs every target for a given time, keeps the corpus and fails on a target with no seed. The readers of the world formats milestones and the stable release use it.
- A hostile plugin and a hostile client as table-driven test cases, so a new host import or packet adds a row. A coverage test fails on a host import with no row.

## Testing

Integration tests assert what a client observes.

- A regression test for each fix. A hostile test plugin and a hostile client run in the checks.

## Benchmarks

- The limits added must not move the gate curves (`cargo xtask bench --gate`, run by hand).

## Docs and decisions

- The threat model, `SECURITY.md`, `docs/design/operations.md`, `docs/design/plugins.md` and `docs/guides/plugins.md` (the new default).
- Skills: `orewyn-plugin-start` (permissions default).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] No open high or medium finding.
- [ ] Every fuzz target ran for the time agreed with the owner, with no crash.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Threat model. 2. Reviews. 3. Fixes. 4. Policy.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The default for permission approval changes to off here. It changes behaviour for admins, so it goes in the release notes.
2. An outside human review is the owner's call and cost.
