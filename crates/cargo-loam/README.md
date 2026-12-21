# cargo-loam

Preview: this API changes before 0.7.3.

The cargo subcommand for Loam plugins. It adds nothing that cargo does not do and prints each cargo command it runs ([ADR 0087](../../docs/adr/0087-cargo-loam-and-its-three-commands.md)).

| Command | What it does |
|---|---|
| `cargo loam new <name> [--template extension\|contract\|scoped]` | Copies a template from `templates/` and sets the plugin ID and crate name |
| `cargo loam build [--release]` | Checks `loam.toml`, generates the bindings of the crate's own WIT into `target/loam/bindings/`, builds for `wasm32-wasip2`, checks the component's imports against the permissions and writes `target/loam/<crate>.wasm` |
| `cargo loam test` | Builds, then runs `cargo test` for each plugin crate with `LOAM_PACKAGE` and `LOAM_PACKAGE_DIR` set |
| `cargo loam test --replay <file>` | Plays a recording that a failed test saved, through `cargo xtask replay` of the checkout |

Install it from a checkout of Loam: `cargo install --path crates/cargo-loam`. It needs `rustup target add wasm32-wasip2`. It uses no network except what cargo does to fetch dependencies, and depends on neither `loam-protocol` nor Wasmtime.
