# ADR-0035. Describe event fields in a sidecar file

## Context

WIT has no annotations for merge rules, timeout results or decision kinds, and the generator and the host must read the same facts.

## Decision

Each event package has a TOML sidecar next to its WIT: `wit/<namespace>/<package>/events.toml`. It holds `[event."id".field.<name>]` tables with `type`, `merge`, `kinds` and `timeout`, an optional `check` (an apply check) and `stages`, and it lists the contract functions that are `read-only` ([ADR-0041](ADR-0041-read-only-calls-in-decide.md)). The host compiles in the sidecars of its own events. A plugin that defines an event carries the same tables in its manifest under `[events.defines."id"]`.

`cargo xtask check` enforces that each field has a merge rule, kinds that the rule accepts and a timeout; Allow only on Veto fields; Modify only on numeric Value fields; Transform only on Pipeline fields.

`ponytail:` decisions are one dynamic record in WIT that the host checks against the sidecar. Upgrade path: a generated typed decision record for each event.

## Consequences

A merge rule is one fact in one file. Guest bindings do not stop a Modify on a text field at compile time; the host refuses it at load for the manifest and drops it at run time.
