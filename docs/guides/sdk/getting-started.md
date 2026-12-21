# Getting started with the Rust SDK

Preview: this API changes before 0.7.3.

This guide takes you from nothing to a plugin that runs in an instance and a test that passes. You need the Rust toolchain of this repository (`rust-toolchain.toml` installs the `wasm32-wasip2` target) and a checkout of Loam. The crate is not on crates.io: during the preview you use a path or git dependency ([ADR 0085](../../adr/0085-sdk-crate-layout.md)).

## 1. Install cargo-loam

```sh
cargo install --path crates/cargo-loam
```

## 2. Make a plugin

```sh
cargo loam new my-plugin            # the extension template; --template contract|scoped|foundation for the others
cd my-plugin
cargo loam build                    # target/loam/my-plugin.wasm
cargo loam test                     # builds, then runs tests/ with the harness
```

`cargo loam new` copies a template from `templates/` ([ADR 0092](../../adr/0092-templates.md)): `extension` (one handler, one component), `contract` (a provider and a consumer plugin), `scoped` (safe at world and region scope) and `foundation` (one plugin that is a foundation and an extension, with a caller for its tests). It sets the crate name and the plugin ID (`acme:my-plugin`) and points the path dependencies at your checkout.

`cargo loam new` also installs the agent [skills](skills.md) into the crate (`--no-skills` leaves them out).

## 3. Read the plugin

A plugin has two files. `loam.toml` is the manifest: the ID, the permissions, the events and queries the plugin uses. `src/lib.rs` is the code. The manifest is the source of truth, and the macros check your code against it at compile time ([ADR 0086](../../adr/0086-loam-toml.md)).

```rust,ignore
// templates/extension/src/lib.rs
#[loam::plugin]
struct Template {
    pings: u32,
}

#[loam::handlers]
impl Template {
    /// Every server list request asks the plugins for a MOTD.
    #[loam::on("loam:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
```

`#[loam::plugin]` marks the struct that holds the plugin's state; it must be `Default`. `#[loam::handlers]` marks the impl block whose methods are handlers. `#[loam::on("...")]` subscribes a method to an event. The handler returns `Decisions<StatusPing>`: a builder that has only the decisions a ping allows, so `cancel()` on a ping does not compile.

## 4. Install it

Copy `target/loam/my-plugin.wasm` into the `plugins/` folder of an instance. The instance loads it, and hot-reloads it when the file changes ([reload](reload.md)).

## Where to go next

- [Concepts](concepts.md): what a plugin can and cannot do.
- [Events](events.md), [contracts](contracts.md), [data](data.md): the three ways a plugin talks to the server.
- [Scopes](scopes.md) and [reload](reload.md): running more than one copy, and keeping state.
- [Testing](testing.md) and [limits](limits.md).
- [Skills](skills.md): how an agent learns to build plugins.
