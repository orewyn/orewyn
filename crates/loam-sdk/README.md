# loam-sdk

Preview: this API changes before 0.7.3.

The guest SDK for Loam plugins written in Rust. The package is `loam-sdk` and the library is `loam`, so plugin code reads `use loam::prelude::*;`. It is a thin, typed layer over the generated guest bindings in `loam-guest` and adds no behaviour that the host does not have.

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
| `text` | Text components, the `text!` macro, and parsers: `mini` (MiniMessage-style tags), `legacy` (`&` codes), `gradient` |
| `kit` | Pure helpers from [`loam-kit`](../loam-kit/README.md): shapes, particle patterns and effects, text to blocks, cooldowns. They compute and never call the host |

Choose the WIT world with a feature: `extension`, `logging-extension` (default), `world-plugin` or `scoped-plugin`. A plugin with its own WIT contract is built with `cargo loam build`, which supplies the world ([ADR 0089](../../docs/adr/0089-plugin-defined-contracts-and-where-bindings-go.md)).

Rules: plugin code is `no_std` (a plugin has no clock, threads or sockets); handles come from the host and cannot be built; the crate depends on `loam-guest` and no host crate. Guides: [docs/guides/sdk/](../../docs/guides/sdk/).
