# Concepts

Preview: this API can still change.

## A plugin is a WebAssembly component

`cargo orewyn build` compiles your crate to a `no_std` component for `wasm32-wasip2`. The host links no WASI: a plugin has no clock, no threads, no sockets, no files and no iteration order that changes between runs. The SDK offers no API for them, and the `clippy.toml` of [getting started](getting-started.md) refuses `SystemTime`, `Instant`, `HashMap` and `thread::spawn` ([ADR-0068](../../adr/ADR-0068-the-sdk-crate-layout-and-the-orewyn-crate-name.md)). Use `ctx.tick()` for time and `BTreeMap` for maps.

## What a plugin does

There is one kind of plugin. It may provide engine contracts, which are contracts that the core defines and calls, hear events, add commands and claim blocks, in any mix. The manifest lists what it uses. `test/plugins/engines` shows one plugin that provides engine contracts and handles an event.

## The manifest and the code

| In `orewyn.toml` | In the code |
|---|---|
| `[[plugin]] id` | `#[orewyn::plugin]` on a struct |
| `[plugin.events."orewyn:status/ping"] sets = ["motd"]` | `#[orewyn::on("orewyn:status/ping")]` on a method |
| `[plugin.queries.players]` | `ctx.query("players")` |
| `[plugin.components."acme:x/seen"]` | `column::<u32>("acme:x/seen")` |
| `[plugin.permissions] request` | what the host lets the call do |

A crate may hold several `[[plugin]]` tables. Then each plugin struct names its ID, and `orewyn::export!(A, B)` lists them. One package then supplies several plugins.

## Handlers and the context

A handler receives `&mut self` (your state), `&mut Ctx` (the call: queries, writes, log, tell) and the event. A write, a raised event and a log line leave the plugin at the line that makes them, as every other change does, and a handler that traps later has still sent them. To change all or nothing, send it in one call, such as a batch of blocks or one `write` for one column. Only a handler or system of the plugin's own tick can write or raise. In a decide handler, a contract call or a block or state hook the call answers with an error ([ADR-1989](../../adr/ADR-1989-plugins-send-changes-when-made.md)). Each handler is one call, and every call has a time limit ([limits](limits.md)). A system (`#[orewyn::tick]`) runs every tick, with or without a query in the manifest. It also runs at the end of each other call of the plugin, so read `ctx.tick()` rather than count its runs. To run code later or every so many ticks, schedule a [timer](events.md#timers) instead of counting ticks.

A read borrows `Ctx` as shared (`&Ctx`), such as `ctx.inventory(player)`, so a helper that only reads can take `&Ctx`. `Ctx::block` is the exception: it takes `&mut Ctx`, because it keeps the section for the next read. An enum of the SDK that can grow with a later version is `#[non_exhaustive]`, so end a `match` on it with a `_` arm.

## Errors

Calls that can fail return `Result<_, orewyn::Error>`. The error is the host's message text. An event handler or hook that answers nothing may return `Result<(), E>`, where `E` implements `Display`: an `Err` is a warning in the instance log with the plugin's ID and the method's name, and changes nothing else, so what the call did before stays. Such a method cannot return any other value. A trap is counted against the plugin; a plugin that traps repeatedly is [paused](../plugins.md#a-plugin-that-keeps-trapping), unless a world uses it. A pause takes nothing that the plugin made.

## Preview status

Names and signatures can still change. Every guide starts with a line that says so; a check in `cargo xtask check` enforces it ([ADR-0074](../../adr/ADR-0074-the-sdk-is-a-preview.md)).
