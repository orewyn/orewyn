# Hot reload and state

Preview: this API changes before 0.7.3.

The host reloads a plugin when its package changes, between two ticks. A plugin that keeps state in its own memory loses it unless it saves it first. A trap restores the same way: the host restarts the plugin and calls `restore` with what the last good `save` returned.

A restart of the instance loses this state, and a [backup](../worlds.md#back-up-and-restore) does not hold it. Keep what must last in [stored data](data.md) or in the [database](../database.md).

## Save and restore

The hooks exist only in the `stateful-world-plugin` world, so set `features = ["stateful-world-plugin"]` on `orewyn` in `Cargo.toml`. A hook method in another world does not compile.

```rust
use orewyn::prelude::*;

#[derive(Default)]
struct Counter {
    total: u32,
}

impl StateHooks for Counter {
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
        Ok(self.total.to_le_bytes().to_vec())
    }

    fn restore(&mut self, _ctx: &mut Ctx, _from: &str, state: Vec<u8>) -> Result<(), Error> {
        if let Ok(bytes) = <[u8; 4]>::try_from(state.as_slice()) {
            self.total = u32::from_le_bytes(bytes);
        }
        Ok(())
    }
}
# let _ = Counter::default();
```

In a `#[orewyn::handlers]` block the same methods carry `#[orewyn::save]` and `#[orewyn::restore]`. `save` returns the whole state as one list of bytes, and `restore` gets the same bytes, with the version that saved them. An empty list means that there is no state: the host then does not call `restore`.

State that lives in components needs no hooks. [Timers](events.md#timers) need none either: the host keeps them, so the new code must understand the names that the old code scheduled. If you change a component's layout, write a migration ([plugins design](../../design/plugins.md)).

## Test it

`reload_at(step)` reloads the plugin between two ticks and compares what players saw with a run that has no reload. A plugin that loses state fails with "the reload changed what players see". See [testing](testing.md).
