# Getting started with the Rust SDK

Preview: this API can still change.

This guide takes you from nothing to a plugin that runs in an instance and a test that passes. You need the Rust toolchain of this repository (`rust-toolchain.toml` installs the `wasm32-wasip2` target) and a checkout of orewyn. The crate is not on crates.io: during the preview you use a path or git dependency ([ADR-0068](../../adr/ADR-0068-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).

## 1. Install cargo-orewyn

```sh
cargo install --path crates/orewyn --bin cargo-orewyn --no-default-features --features cargo-orewyn
```

Keep the checkout: `cargo orewyn new` takes its templates and skills from it ([ADR-0695](../../adr/ADR-0695-cargo-orewyn-takes-the-templates-from-its-checkout.md)).

## 2. Make a plugin

```sh
cargo orewyn new my-plugin            # the plugin template; --template contract|provider|mob for the others
cd my-plugin
cargo orewyn build                    # target/orewyn/my-plugin.wasm
cargo orewyn test                     # builds, then runs tests/ with the harness
```

`cargo orewyn new` copies a template from `templates/` ([ADR-0073](../../adr/ADR-0073-the-template-set.md)): `plugin` (one handler, one component), `contract` (a provider and a consumer plugin), `provider` (one plugin that provides engine contracts and handles an event, with a caller for its tests). It sets the crate name and the plugin ID (`acme:my-plugin`) and points the path dependencies at your checkout.

`cargo orewyn new` also installs the agent [skills](skills.md) into the crate (`--no-skills` leaves them out).

## 3. Read the plugin

A plugin has two files. `orewyn.toml` is the manifest: the ID, the permissions, the events and queries the plugin uses. `src/lib.rs` is the code. The manifest is the source of truth, and the macros check your code against it at compile time ([ADR-0069](../../adr/ADR-0069-the-manifest-file-and-how-it-is-embedded.md)).

```rust,ignore
// templates/plugin/src/lib.rs
#[orewyn::plugin]
struct Template {
    pings: u32,
}

#[orewyn::handlers]
impl Template {
    /// Every server list request asks the plugins for a MOTD.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
```

`#[orewyn::plugin]` marks the struct that holds the plugin's state; it must be `Default`. `#[orewyn::handlers]` marks the impl block whose methods are handlers. `#[orewyn::on("...")]` subscribes a method to an event. The handler returns `Decisions<StatusPing>`: a builder that has only the decisions a ping allows, so `cancel()` on a ping does not compile.

## 4. Install it

Copy `target/orewyn/my-plugin.wasm` into the `plugins/` folder of an instance. The instance loads it, and hot-reloads it when the file changes ([reload](reload.md)). A plugin that asks for permissions stays off until `orewyn.toml` approves them; the instance prints the lines to add ([plugin guide](../plugins.md)).

## Where to go next

- [Concepts](concepts.md): what a plugin can and cannot do.
- [Events](events.md), [contracts](contracts.md), [data](data.md): the three ways a plugin talks to the server.
- [Worlds](scopes.md) and [reload](reload.md): state for each world, and keeping state.
- [Testing](testing.md) and [limits](limits.md).
- [Skills](skills.md): how an agent learns to build plugins.
