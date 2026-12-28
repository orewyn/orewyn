# ADR-0768. Plugins use NBT paths on values they hold

## Context

`/data` reads and changes block entities too, which a plugin holds as values and `host:nbt` does not reach. A change by `host:nbt` reports nothing, and vanilla answers with what changed. A plugin cannot link the path engine of the instance.

## Decision

- `host:nbt/path` runs a vanilla NBT path on a value that the plugin sends: select, merge, set, remove and insert into a list, with the engine of `host:nbt`. It answers in the call, with how many tags changed or why the path does not fit.
- It also answers the text component that vanilla shows for a value.
- It touches nothing of the world, so it takes the permission `host:registry/read`, which already reads SNBT, and no permission over data.

## Consequences

- A value crosses into the instance and back for each call. It is at most 2 MiB, and at most 256 KiB to be shown.
- Keys that start `orewyn` are not shown and cannot be changed, as with `host:nbt`.
