# Principles and engineering rules

These rules apply to every change. The milestone prompt [protocol and status](../milestones/protocol-and-status.md) is their source.

## Principles

- **YAGNI**: build only what the current milestone needs. The schema's version range and the edge boundary are the only parts built for later.
- **KISS**: the simplest design that meets the acceptance criteria.
- **DRY**: one source of truth for each fact. The schema for packets, `data/vanilla/` for vanilla data, `AGENTS.md` for agent rules. Extract shared code at the third copy. Generated code is exempt.
- **Single responsibility**: one purpose for each crate and module, stated in the crate README.
- **Open/closed**: extend through traits only where behaviour really varies.
- **Liskov substitution**: every trait implementation keeps the trait's documented contract.
- **Interface segregation**: small traits with few methods.
- **Dependency inversion**: crates depend on neutral types. A trait needs two implementations, a crate boundary or a test seam.
- **Illegal states unrepresentable**: typestate for connection states, newtypes for IDs and units, enums instead of booleans or strings.
- **Parse, do not validate**: decode network bytes once into valid types. Later code never checks them again.
- **Fail fast**: stop at the first bad input with a clear reason.
- **Least privilege**: private by default, the smallest public API.

## All cores

Work that grows with players, mobs, worlds or plugins runs on all cores. A step of the tick that cannot has a note at its code that says why. The metrics give the time of each step ([ADR-0579](../adr/ADR-0579-speedup-per-core-is-measured-per-step.md)).

## Standalone

Orewyn is complete on its own; plugins and the SDK are additions to it ([ADR-0553](../adr/ADR-0553-orewyn-is-standalone.md)).

- An instance runs and is fully tested with no plugin installed beyond the fixtures of its own tests.
- Nothing here depends on or knows about a particular plugin or product built on Orewyn: not in code, tests, config or docs.
- What a plugin needs becomes a generic host capability, described by what it does, never by who asked for it.

## Idiomatic Rust

- Follow the Rust API Guidelines and the [coding standards](coding-standards.md), which name the check behind each rule. `clippy::pedantic` is on; allow a lint only with `reason = "..."`.
- `unsafe_code` is forbidden and `missing_docs` denied in every crate, through the workspace lints.
- No `unwrap`, `expect` or `panic` outside tests. Clippy enforces this.
- No `as` casts that can lose data. Use `TryFrom`. Use checked arithmetic on network values.
- `#[non_exhaustive]` on public enums that can grow. `#[must_use]` on results and builders.
- `thiserror` in libraries, `anyhow` only in the binary and xtask. Each error says what failed and with which input.
- Logs, metrics and traces follow [telemetry.md](telemetry.md).
- Never iterate a hash map where the order changes output.

## Reliability

- Secure by default: the [security standards](security.md) hold the threat model, the rules and the defaults. A fresh instance is safe on the open internet, and a weaker setting is the admin's choice.
- Every length from the network has a limit; each connection's memory has a limit. A count that a peer sends is a claim, not a size to reserve.
- Every network wait has a timeout: handshake, login, session check, keep-alive. The way from connect to play has one total deadline.
- Every client has a packet budget; a limit that one client reaches never costs another.
- No blocking calls in async code. Tasks are safe to cancel.
- Channels and queues are bounded. Slow clients get backpressure, then a disconnect.
- Connections are limited in total and per address. Connections over a limit are refused with a reason.
- One task per connection. A failure in one connection never affects another.
- SIGINT and SIGTERM stop accepting, disconnect clients with a reason, then exit.
- A session server failure refuses new online-mode logins with a clear reason. Connected players are unaffected.

## Reuse and repeatability

The owner asked on 2026-12-21 for repeatable and reusable code. These rules make that concrete; each milestone prompt from the movement milestone on lists what it reuses and what it adds for later ones, under "Shared and reused code".

- Before new code, search for code that does the job and extend it. `cargo xtask check` refuses a copied block and an item that nothing uses ([ADR-0539](../adr/ADR-0539-refuse-copied-and-unused-code.md)). A second copy of a mechanism needs an ADR that says why.
- A mechanism that later milestones need (a behaviour library, a test harness, a recorder, a codec) lives in its own module or crate with a documented public API, not inside its first user.
- Many similar things (blocks, mobs, recipes, formats) are one shared engine plus data or a small file each, with a coverage test that fails when one is missing.
- Every result can be produced again: fixed seeds, fixed tick counts, ordered iteration, pinned tool and reference versions, and one `cargo xtask` command for each recording, comparison or generated file.
