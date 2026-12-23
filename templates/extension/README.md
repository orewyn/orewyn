# extension template

Preview: this API changes before 0.7.3.

The smallest useful plugin. It shows one event handler with a Set decision (the MOTD), one shared component and one query.

Declares: instance scope only.

```
cargo orewyn build      # the package is target/orewyn/<name>.wasm
cargo orewyn test       # builds, then runs tests/ with the harness
cp target/orewyn/<name>.wasm <instance>/plugins/   # install it
```

Start from `src/lib.rs` and `orewyn.toml`; each key of the manifest has a comment. The [getting-started guide](../../docs/guides/sdk/getting-started.md) walks through it.
