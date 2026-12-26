# 0077. `orewyn:lifecycle`: keyed state entries and migrations

Status: superseded by [i1585](i1585-the-state-of-a-plugin-is-one-piece.md)

## Context

The design says the host holds state and plugins hold code. For plugin memory the host needs a way to take the state out of the old copy and give it to the new one. [ADR 0069](0069-merge-and-split-hooks.md) did that for merges and splits with opaque bytes.

## Decision

- A plugin that keeps memory state exports `orewyn:lifecycle/state@0.1.0` (`save`, `restore`). `save` returns `list<entry>`; an entry is a scope key and the plugin's own bytes. `restore(from-version, entries)` receives them on the new copy. `from-version` is the version of the plugin that saved.
- A scope key is `instance`, `world(string)` or `section(world, x, z)`. The host stores the entries and never reads the bytes.
- A plugin that changes a component layout also exports `orewyn:lifecycle/migrate@0.1.0`: `migrate(component, from-version, rows, bytes) -> bytes` ([ADR 0081](0081-migrations-on-column-copies.md)).
- The interfaces are not host contracts (no `orewyn:contract` marker): nobody calls them but the host, and they carry records, which the contract value type does not. The host calls them with Wasmtime values.
- The hooks of 0069 stay as they are. `merge-out` and `split-out` hand bytes from one copy to another at run time; `save` and `restore` hand keyed entries from a copy to its successor. One plugin can implement both with the same serialiser. The host does not derive one from the other: a region copy's `save` returns its section entries, and the host routes them ([ADR 0078](0078-routing-state-on-a-scope-change.md)).
- A plugin without the export loses memory state at a reload and after a trap. The host logs this once at load.
- Test plugins get the guest bindings from two new worlds: `reload-plugin` (state) and `migrating-plugin` (state and migrate).

## Consequences

One serialisation path serves save, reload and, after the stable release, shard migration. A plugin author writes `save` and `restore` once. The SDK side (derive macros, versioned formats) waits for the Rust SDK milestone.
