# i1585. The state of a plugin is one piece

Status: accepted

## Context

[ADR 0077](0077-the-lifecycle-contract-and-state-entries.md) made `save` return a list of entries, each keyed by the instance, a world or a section of a world. The keys existed to route each entry to the right copy when the scope of a plugin changed ([ADR 0078](0078-routing-state-on-a-scope-change.md)). [ADR i1582](i1582-each-plugin-runs-once.md) made each plugin run once on an instance, so there is one receiver and nothing to route.

## Decision

This replaces ADRs 0077 and 0078.

- A plugin that keeps memory state exports `orewyn:lifecycle/state@0.1.0`: `save() -> result<list<u8>, string>` and `restore(from-version, state: list<u8>) -> result<_, string>`. The bytes are the plugin's own serialisation. The host stores them and never reads them. `from-version` is the version of the plugin that saved.
- An empty list means that there is no state. The host does not call `restore` with it.
- The SDK has `#[orewyn::save]` and `#[orewyn::restore]` (trait `StateHooks`), with `Vec<u8>` and no key.
- A plugin that changes a component layout also exports `orewyn:lifecycle/migrate@0.1.0` ([ADR 0081](0081-migrations-on-column-copies.md)).
- The interfaces are not host contracts: only the host calls them, with Wasmtime values.
- A plugin without the export loses memory state at a reload and after a trap. The host logs this once at load.

## Consequences

A plugin author writes one serialisation and no keys. The host moves state only from a copy to its successor. If a later version moves state between instances, for example by world, it comes back as a new version of the contract, with the keys that this move needs. A plugin built against the keyed shape must be built again.
