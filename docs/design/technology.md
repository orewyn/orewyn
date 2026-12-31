# Technology choices and licence

The core is Rust. Plugins are WebAssembly components on Wasmtime, with contracts in WIT.

| Decision | Choice | Reason |
|---|---|---|
| Core language | Rust | No garbage-collector pauses with large chunk memory. Control of memory layout. Wasmtime is a Rust library. |
| Plugin runtime | Wasmtime, component model, WIT | Isolation, time limits, hot reload, typed SDKs in many languages |
| Plugin tier 1 | Native Rust crates, compiled in | Hot paths: chunk storage, lighting, physics |
| Plugin tier 2 | WebAssembly components | Default for all other plugins |
| Plugin tier 3 | External services over the network | Cluster services, web panel, chat bridges |
| Contracts | One WIT set for tiers 1 and 2 | A plugin can move from WebAssembly to native code if profiling shows a need. Needs the platform's own code generator. |
| Telemetry | OpenTelemetry, written with `tracing` and exported over OTLP or to Prometheus | One model for logs, metrics and traces that every backend reads ([telemetry.md](telemetry.md), [ADR-0541](../adr/ADR-0541-opentelemetry-for-logs-metrics-and-traces.md)) |

Go was not selected:

- wazero, the main Go WebAssembly runtime, does not support the component model (Gravity project notes).
- The Go plugin package needs the same toolchain for host and plugin, does not support Windows, and cannot unload plugins. Thus it cannot do hot reload.

Risk: the Bedrock ecosystem in Go (gophertunnel, Dragonfly) is more mature than in Rust. The team must write more of the Bedrock layer.

## Platforms

A [release](../guides/github-actions.md#releases) has programs for each of these targets ([ADR-3469](../adr/ADR-3469-a-release-each-week-for-linux-windows-and-macos.md)). There is no container image yet.

| Platform | Target | Level |
|---|---|---|
| Linux on x86-64 | `x86_64-unknown-linux-gnu` | Supported: the full suite passes before each release |
| Linux on ARM64 | `aarch64-unknown-linux-gnu` | Supported: the program is started before each release |
| Windows on x86-64 and ARM64 | `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` | No promise: the program is started before each release |
| macOS on x86-64 and ARM64 | `x86_64-apple-darwin`, `aarch64-apple-darwin` | No promise: built on Linux and not started |

On Windows the instance does not check who can read its secrets or write to its cache of compiled plugins, which holds machine code that it runs. Limit its folder to the user that runs it.

A bug that only macOS or Windows has does not block a release. A fix for one is welcome.

## Licence

The core, the SDKs and the contracts use the MIT licence.

Vanilla data is Mojang's work. The project does not license it under MIT or under any other licence, and grants no rights to it. It lives in `data/vanilla/`, with its own notice. The MIT licence file names `data/vanilla/` as excluded. Use of the data must follow the Minecraft EULA and the Mojang usage guidelines.

The TDD has the repository include vanilla data. The owner later decided not to commit it: `cargo xtask extract-data` fetches it from Mojang ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)).
