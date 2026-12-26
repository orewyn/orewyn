# Limits

Preview: this API changes before 0.7.3.

## What a plugin cannot do

- No clock, threads, sockets or files. `std::time`, `HashMap` and `thread::spawn` are refused by the template's `clippy.toml`. Long calculations run as [jobs](data.md#run-long-work-beside-the-tick).
- No WASI. `cargo orewyn build` fails when the package imports anything the manifest's permissions do not grant, and it names the import.
- No `unsafe`. The template forbids it.
- No access to the Java protocol: plugins see neutral types only ([ADR 0006](../../adr/0006-one-protocol-variant-behind-the-edge.md)).

## What the host enforces

- **Time.** Each call has a deadline (the plugin time limit, see the [plugins guide](../plugins.md)). A call that runs past it is stopped, the plugin is turned off after repeated failures, and the host logs the reason. A [plugin that a world uses](../plugins.md#plugins-that-a-world-uses) stays on.
- **Memory.** Each plugin copy has a memory limit set by the admin.
- **Jobs.** A [job](data.md#run-long-work-beside-the-tick) has the same memory limit and its own deadline, `plugin-limits.job-deadline-ms`.
- **Telemetry.** A plugin has at most 32 metrics with 256 sets of attributes ([telemetry](telemetry.md#limits)).
- **More time or memory.** A plugin that needs more than the instance gives asks for it in its `orewyn.toml`. The admin must then set `raise-limits = true` for it; until then it runs with the instance's limits, so it must not depend on having more. Ask only for what you measured: a long call usually holds the tick for every player.

```toml
[plugin.limits]
hard-deadline-ms = 100   # 1 to 1000
memory-mib = 128         # 1 to 4096
```
- **Permissions.** A plugin that calls an import its manifest did not request does not load.

## Preview limits of the SDK

- `Random` takes its seed from values that the plugin picks, such as an ID, the tick and a hash of the world name, because the host offers no world seed yet.
- A test player cannot be placed in a named world without a plugin that moves players.
- A harness step is three server ticks; there is no finer control.
- Contracts defined by a plugin are registered as exclusive and show no description in the host's catalogue ([ADR 0094](../../adr/0094-dynamic-contracts-in-the-host.md)).
- Only Rust has an SDK. The [contracts](contracts.md) are WIT, so other languages can use them with their own bindings.
- The first-party test plugins (`test/plugins/*`) stay on the raw `orewyn_shared::guest` bindings: they exist to test the host below the SDK. The templates use the SDK.
