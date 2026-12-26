# ADR-0574. The state of a plugin is one piece

## Context

Each plugin runs once on an instance ([ADR-0571](ADR-0571-each-plugin-runs-once.md)), so its state has one receiver and nothing to route.

## Decision

- A plugin that keeps memory state exports `orewyn:lifecycle/state@0.1.0`: `save() -> result<list<u8>, string>` and `restore(from-version, state: list<u8>) -> result<_, string>`. The bytes are the plugin's own serialisation, which the host stores and never reads. `from-version` is the version of the plugin that saved.
- An empty list means that there is no state. The host does not call `restore` with it.
- The SDK has `#[orewyn::save]` and `#[orewyn::restore]` (trait `StateHooks`), with `Vec<u8>` and no key.
- A plugin that changes a component layout also exports `orewyn:lifecycle/migrate@0.1.0` ([ADR-0064](ADR-0064-migrations-on-column-copies.md)).
- These interfaces are not host contracts: only the host calls them.
- A plugin without the export loses memory state at a reload and after a trap. The host logs this once at load.

## Consequences

Moving state between instances, for example by world, needs a new version of the contract with keys for it.
