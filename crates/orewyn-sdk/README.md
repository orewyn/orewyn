<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-sdk

Preview: this API changes before 0.7.3.

The guest SDK for orewyn plugins written in Rust. The package is `orewyn-sdk` and the library is `orewyn`, so plugin code reads `use orewyn::prelude::*;`. It is a thin, typed layer over the generated guest bindings in `orewyn_shared::guest` and adds no behaviour that the host does not have.

| Module | What it wraps |
|---|---|
| `plugin` | The plugin type, start, scope context |
| `events` | Typed events and decision builders, one method for each kind a field allows |
| `contracts` | Typed calls to contracts; every call returns `Result` |
| `components` | Typed slices over query columns, write columns |
| `commands` | The command buffer: log lines and raised events |
| `messages` | The host message bus, by world or region key |
| `hooks` | Save, restore, merge and split hooks |
| `random` | The seeded generator for an entity or chunk |
| `text` | Text components and the `text!` macro |
| `particles` | Particles with options, in frames |
| `schematic`, `structure_file` | Sponge schematics and vanilla structure files |

Choose the WIT world with a feature: `extension`, `logging-extension` (default), `world-plugin` or `stateful-world-plugin`. A plugin with its own WIT contract is built with `cargo orewyn build`, which supplies the world ([ADR 0089](../../docs/adr/0089-plugin-defined-contracts-and-where-bindings-go.md)).

Rules: plugin code is `no_std` (a plugin has no clock, threads or sockets); handles come from the host and cannot be built; the crate depends on `orewyn_shared::guest` and no host crate. Guides: [docs/guides/sdk/](../../docs/guides/sdk/).
