# Limits

Preview: this API can still change.

## What a plugin cannot do

- No clock, threads, sockets or files. `std::time`, `HashMap` and `thread::spawn` are refused by the `clippy.toml` of [getting started](getting-started.md). Long calculations run as [jobs](data.md#run-long-work-beside-the-tick).
- No WASI. `cargo orewyn build` fails when the package imports anything the manifest's permissions do not grant, and it names the import.
- No `unsafe`. `#![forbid(unsafe_code)]` keeps it out.
- No access to the Java protocol: plugins see neutral types only ([ADR-0005](../../adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).

## What the host enforces

- **Time.** A tick waits at most the hard deadline for a call that it needs at once: a decision, the apply hook of your own event, a command inside a command, a use of a claimed block and a station question. A later answer is dropped, the fields take their timeout results, and what a claimed block handler sets afterwards is refused. Your handler is not stopped, and further such calls time out at once until it ends. Every call also has a hang deadline, 10 seconds by default ([plugins guide](../plugins.md)). A call that runs past it is stopped, repeated failures [pause the plugin](../plugins.md#a-plugin-that-keeps-trapping), and the host logs the reason. A [plugin that a world uses](../plugins.md#plugins-that-a-world-uses) stays on.
- **Memory.** Each plugin copy has a memory limit set by the admin. All its linear memories count against it together.
- **What one call carries.** The arguments and results that the host copies out of a plugin cost at most the memory limit, and at most 128 MiB. A `list<u8>` of a typed call costs its length. In a call without static types, each element costs 48 bytes, so a byte list of 1 MiB costs 48 MiB. A call over the limit traps.
- **Parts of a component.** A component has at most 8 core instances, 2 memories and 4 tables. A component over these does not load. One that `cargo orewyn build` makes has 3, 1 and 2.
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
- Contracts defined by a plugin are registered as exclusive and show no description in the host's catalogue ([ADR-0075](../../adr/ADR-0075-dynamic-contracts-in-the-host.md)).
- Only Rust has an SDK. The [contracts](contracts.md) are WIT, so other languages can use them with their own bindings.
- The first-party test plugins (`test/plugins/*`) stay on the raw `orewyn_shared::guest` bindings: they exist to test the host below the SDK. The examples use the SDK.
