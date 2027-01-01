# Getting started with the Rust SDK

Preview: this API can still change.

This guide takes you from nothing to a plugin that runs in an instance and a test that passes. You need the Rust toolchain of this repository (`rust-toolchain.toml` installs the `wasm32-wasip2` target) and a checkout of Orewyn. The crate is not on crates.io: during the preview you use a path or git dependency ([ADR-0068](../../adr/ADR-0068-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).

## 1. Install cargo-orewyn

```sh
cargo install --path crates/orewyn --bin cargo-orewyn --no-default-features --features cargo-orewyn
```

Keep the checkout: the tests of a plugin take the vanilla data from it.

## 2. Make a plugin

A plugin is a Rust crate with a manifest. These are all the files of a small one: it counts the requests of the server list and shows the count in the MOTD. Put them in a new folder, or add the crate to a repository that exists.

`Cargo.toml`:

```toml
[package]
name = "my-plugin"
version = "0.1.0"
edition = "2024"
publish = false

# A plugin is a WebAssembly component (cdylib); the rlib lets `cargo test` link it.
[lib]
crate-type = ["cdylib", "rlib"]

# This crate is its own workspace. Leave this out for a crate of a workspace.
[workspace]

[dependencies]
# Preview: the SDK is not on crates.io. Name a commit of Orewyn, or a `path` into a checkout.
orewyn = { package = "orewyn-sdk", git = "https://github.com/orewyn/orewyn", rev = "<commit>", default-features = false, features = ["plugin"] }

[dev-dependencies]
orewyn = { package = "orewyn-sdk", git = "https://github.com/orewyn/orewyn", rev = "<commit>", default-features = false, features = ["test"] }

[profile.release]
opt-level = "s"
panic = "abort"
lto = true
strip = true

[lints.rust]
unsafe_code = "forbid"
```

Until the [API freeze](../../milestones/api-freeze.md), name the commit of the Orewyn build that runs the plugin, and build the plugin again for each new build. A contract keeps its version when it changes, so the version does not show a difference ([ADR-3593](../../adr/ADR-3593-a-contract-keeps-its-version-until-the-api-freeze.md)).

`orewyn.toml`, the manifest:

```toml
# The manifest of this crate: one [[plugin]] table for each plugin.
# `cargo orewyn build` checks it and writes it into the package.

[[plugin]]
# The plugin ID: `vendor:name`, lowercase.
id = "example:motd"
version = "0.1.0"

# What the plugin asks the admin to approve.
[plugin.permissions]
request = ["host:players/read"]

# The events the plugin decides on. `sets` names the fields it sets.
[plugin.events."orewyn:status/ping"]
sets = ["motd"]

# A component type that this plugin defines. Its name starts with the plugin's
# namespace; `size` is the bytes of one row.
[plugin.components."example:motd/seen"]
size = 4

# A query: the rows of entities that have all the `read` components.
# `fresh` finds players that have not been seen and gives them the component.
[plugin.queries.fresh]
read = ["host:player/profile"]
without = ["example:motd/seen"]
write = ["example:motd/seen"]

# `players` reads the component of the players that have it.
[plugin.queries.players]
read = ["host:player/profile", "example:motd/seen"]
write = ["example:motd/seen"]
```

`src/lib.rs`, the code:

```rust,ignore
// test/plugins/motd/src/lib.rs
//! The smallest useful plugin: it sets the MOTD of the server list.
//!
//! - one event handler with a Set decision (`ping`),
//! - one shared component (`example:motd/seen`, in `orewyn.toml`),
//! - one query (`players`) and a system that writes the component.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

const SEEN: &str = "example:motd/seen";

/// The plugin. Its state lives in this struct; it must be `Default`.
#[orewyn::plugin]
struct Motd {
    pings: u32,
}

#[orewyn::handlers]
impl Motd {
    /// Every server list request asks the plugins for a MOTD.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        self.pings += 1;
        let seen: u32 = ctx
            .query("players")
            .map_or(0, |q| q.column::<u32>(SEEN).iter().sum());
        Decisions::new().set_motd(text!("Ping {}, {} visits so far", self.pings, seen).color("gold"))
    }

    /// A system: it runs on the tick event, once a tick.
    #[orewyn::tick]
    fn count_visits(&mut self, ctx: &mut Ctx) {
        // New players start at 1, players that have the component go up by 1.
        let fresh = ctx.query("fresh").map_or(0, |q| q.rows());
        let _ = ctx.write("fresh", SEEN, &alloc_vec(1, fresh));
        let next: Vec<u32> = ctx
            .query("players")
            .map(|q| q.column::<u32>(SEEN).iter().map(|n| n.saturating_add(1)).collect())
            .unwrap_or_default();
        let _ = ctx.write("players", SEEN, &next);
    }
}

fn alloc_vec(value: u32, len: usize) -> Vec<u32> {
    vec![value; len]
}
```

`tests/scenario.rs`:

```rust,ignore
// test/plugins/motd/tests/scenario.rs
//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn::test::prelude::*;

#[test]
fn the_motd_counts_server_list_requests() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(2)
        .status_at(4)
        .assert(|view| {
            let motds = view.statuses();
            assert_eq!(motds.len(), 2);
            assert!(motds[0].value.contains("Ping 1"), "{:?}", motds[0]);
            assert!(motds[1].value.contains("Ping 2"), "{:?}", motds[1]);
        });
}

#[test]
fn the_plugin_gives_the_same_answers_in_every_scope_it_declares() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(3)
        .assert(|_| {});
}
```

`clippy.toml`, which refuses what a plugin does not have:

```toml
# A plugin has no clock, no threads, no sockets and no iteration order that
# can change between runs. The SDK offers no API for them; clippy refuses them too.
disallowed-types = [
    { path = "std::time::SystemTime", reason = "a plugin has no clock: use ctx.tick()" },
    { path = "std::time::Instant", reason = "a plugin has no clock: use ctx.tick()" },
    { path = "std::collections::HashMap", reason = "iteration order changes between runs: use BTreeMap" },
    { path = "std::collections::HashSet", reason = "iteration order changes between runs: use BTreeSet" },
]
disallowed-methods = [
    { path = "std::thread::spawn", reason = "a plugin cannot start threads" },
]
disallowed-macros = []
```

Change the ID `example:motd`, and the component name in the manifest and the code, to your own. Then build and test it:

```sh
cargo orewyn build                    # target/orewyn/my-plugin.wasm
cargo orewyn test                     # builds, then runs tests/ with the harness
```

With access to [orewyn/template](https://github.com/orewyn/template), which is private, `copier copy --data kind=plugin https://github.com/orewyn/template.git my-plugin` makes a whole plugin repository instead, with checks and workflows.

The crates in `test/plugins/` of Orewyn are larger examples: `greeting` (a provider of a contract and its consumer), `engines` (one plugin that provides engine contracts, with a caller for its tests) and `worm` (a [mob](mobs.md) of a plugin).

## 3. Read the plugin

`orewyn.toml` is the manifest: the ID, the permissions, the events and queries the plugin uses. `src/lib.rs` is the code. The manifest is the source of truth, and the macros check your code against it at compile time ([ADR-0069](../../adr/ADR-0069-the-manifest-file-and-how-it-is-embedded.md)).

`#[orewyn::plugin]` marks the struct that holds the plugin's state; it must be `Default`. `#[orewyn::handlers]` marks the impl block whose methods are handlers. `#[orewyn::on("...")]` subscribes a method to an event. The handler returns `Decisions<StatusPing>`: a builder that has only the decisions a ping allows, so `cancel()` on a ping does not compile.

## 4. Install it

Copy `target/orewyn/my-plugin.wasm` into the `plugins/` folder of an instance. The instance loads it, and hot-reloads it when the file changes ([reload](reload.md)). A plugin that asks for permissions stays off until `orewyn.toml` approves them; the instance prints the lines to add ([plugin guide](../plugins.md)).

## Where to go next

- [Concepts](concepts.md): what a plugin can and cannot do.
- [Events](events.md), [contracts](contracts.md), [data](data.md): the three ways a plugin talks to the server.
- [Worlds](scopes.md) and [reload](reload.md): state for each world, and keeping state.
- [Testing](testing.md) and [limits](limits.md).
