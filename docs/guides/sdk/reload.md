# Hot reload and state

Preview: this API changes before 0.7.3.

The host reloads a plugin when its package changes, between two ticks. A plugin that keeps state in its own memory loses it unless it saves it first. A trap restores the same way: the host restarts the plugin and calls `restore` with what the last good `save` returned.

A restart of the instance loses this state, and a [backup](../worlds.md#back-up-and-restore) does not hold it. Keep what must last in [stored data](data.md) or in the [database](../database.md).

## Save and restore

The hooks exist only in the `stateful-world-plugin` world, so set `features = ["stateful-world-plugin"]` on `orewyn` in `Cargo.toml`, also for a plugin that only runs at instance scope. A hook method in another world does not compile. A plugin with its own WIT also needs a scope beyond instance in `[plugin.scaling] safe`.

```rust
use orewyn::prelude::*;

#[derive(Default)]
struct Counter {
    total: u32,
}

impl StateHooks for Counter {
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        Ok(vec![StateEntry::instance(self.total.to_le_bytes().to_vec())])
    }

    fn restore(&mut self, _ctx: &mut Ctx, _from: &str, entries: Vec<StateEntry>) -> Result<(), Error> {
        for entry in entries {
            if let Ok(bytes) = <[u8; 4]>::try_from(entry.bytes.as_slice()) {
                self.total = u32::from_le_bytes(bytes);
            }
        }
        Ok(())
    }
}
# let _ = Counter::default();
```

In a `#[orewyn::handlers]` block the same methods carry `#[orewyn::save]` and `#[orewyn::restore]`. Entries are keyed by owner: the instance, a world, or a section of a world, so a copy at world or region scope saves its own share.

State that lives in components needs no hooks. [Timers](events.md#timers) need none either: the host keeps them, so the new code must understand the names that the old code scheduled. If you change a component's layout, write a migration ([plugins design](../../design/plugins.md)).

## Test it

`reload_at(step)` reloads the plugin between two ticks and compares what players saw with a run that has no reload. A plugin that loses state fails with "the reload changed what players see". See [testing](testing.md).
