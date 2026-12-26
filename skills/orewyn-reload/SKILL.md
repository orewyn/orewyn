---
name: orewyn-reload
description: Use when an orewyn plugin must keep its state across a hot reload or a trap: save and restore hooks, component versions, migrations and periodic saves.
---
Preview: this API changes before 0.7.3.

# Keep state across a reload or a trap

The host reloads a plugin between two ticks when its package changes. A trap restarts it. Memory state is lost unless the plugin saves it. A restart of the instance loses it with or without a save, and a backup does not hold it: keep what must last in stored data (`orewyn-extension`) or the database.

## Steps

1. Put state in a component when you can: the host keeps it and no hook is needed. Pending work belongs in a timer (`ctx.after`, `ctx.every`, see `orewyn-extension`): the host keeps it across a reload and a trap, so never save it, but keep the new code able to read the old timer names.
2. For memory state, write `#[orewyn::save]` and `#[orewyn::restore]`, and set `features = ["stateful-world-plugin"]` on `orewyn` in `Cargo.toml` (the hooks exist only in that world).
3. If you change a component's layout, raise its `version` and name the old versions in `migrates-from`.
4. Test with `.reload_at(step)`.

```rust,ignore
// skills/orewyn-reload/examples/counter/src/lib.rs
#[orewyn::save]
fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
```

`save` runs before a reload and at intervals, so a trap restores the last good state. `save` returns one list of bytes, and `restore` gets the same bytes; an empty list means no state, and `restore` is not called. Read the bytes defensively: state from an older version may be shorter.

```toml manifest
[[plugin]]
id = "acme:counter"
version = "0.1.0"
kind = "extension"

[plugin.components."acme:counter/total"]
size = 8
version = 2
migrates-from = [1]
```

A component that an old version defined and the new one does not is listed in `dropped-components`.

## Does not cover

Tests: `orewyn-testing`. Docs: [reload guide](../../docs/guides/sdk/reload.md).

The hook trait is `orewyn::hooks::StateHooks`.
