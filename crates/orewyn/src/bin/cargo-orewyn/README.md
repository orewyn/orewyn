<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# cargo-orewyn

Preview: this API can still change.

The cargo subcommand for orewyn plugins. It adds nothing that cargo does not do and prints each cargo command it runs ([ADR-0070](../../../../../docs/adr/ADR-0070-cargo-orewyn-and-its-three-commands.md)).

| Command | What it does |
|---|---|
| `cargo orewyn new <name> [--template plugin\|contract\|provider\|mob]` | Copies a template from `templates/` and sets the plugin ID and crate name |
| `cargo orewyn build [--release]` | Checks `orewyn.toml`, generates the bindings of the crate's own WIT into `target/orewyn/bindings/`, builds for `wasm32-wasip2`, checks the component's imports against the permissions and writes `target/orewyn/<crate>.wasm` |
| `cargo orewyn test` | Builds, then runs `cargo test` for each plugin crate with `OREWYN_PACKAGE`, `OREWYN_PACKAGE_DIR` and, where needed, `OREWYN_DATA_DIR` set ([vanilla data](../../../../../docs/guides/sdk/testing.md#vanilla-data)) |
| `cargo orewyn test <name>` | The same, but runs only the tests whose names contain `<name>`, as `cargo test <name>` does |
| `cargo orewyn test --replay <file>` | Plays a recording that a failed test saved, through `cargo xtask replay` of the checkout |

Install it from a checkout of orewyn: `cargo install --path crates/orewyn --bin cargo-orewyn --no-default-features --features cargo-orewyn`. The installed binary takes the templates and the skills from that checkout, so keep the checkout ([ADR-0696](../../../../../docs/adr/ADR-0696-cargo-orewyn-takes-the-templates-from-its-checkout.md)). `OREWYN_TEMPLATES` names another `templates/` folder. It needs `rustup target add wasm32-wasip2`. It uses no network except what cargo does to fetch dependencies, and depends on neither `orewyn::protocol` nor Wasmtime.
