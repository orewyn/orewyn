# 0042. The sidecar event file

Status: accepted

## Context

WIT has no annotations for merge rules, timeout results or decision kinds. The event pipeline milestone prompt needs all three for each event field, and the contract generator and the host must read the same facts.

## Decision

Each event package has a TOML sidecar next to its WIT: `wit/<namespace>/<package>/events.toml`. It holds `[event."id".field.<name>]` tables with `type`, `merge`, `kinds` and `timeout`, and an optional `check` (an apply check) and `stages`. It also lists the contract functions that are `read-only` ([ADR 0048](0048-read-only-calls-in-decide.md)). Rejected: tags in WIT doc comments, one WIT record type for each merge rule. The host compiles the sidecars of the host events in and parses them at start. A plugin that defines an event carries the same tables in its manifest, under `[events.defines."id"]`, because a built package has no files next to it. `cargo xtask check` parses every sidecar and checks the rules of the format: each field has a merge rule, kinds that the rule accepts and a timeout; Allow only on Veto fields; Modify only on numeric Value fields; Transform only on Pipeline fields. `cargo xtask docs` writes `docs/reference/events.md` from the sidecars. ponytail: the decision types are one dynamic record in WIT and the host checks each decision against the sidecar. Upgrade path: the contract generator emits one typed decision record for each event.

## Consequences

A merge rule is one fact in one file. A new host event needs a sidecar entry and no Rust change in the merge code. The guest bindings do not stop a Modify on a text field at compile time; the host refuses it at load for the manifest and drops it at run time.
