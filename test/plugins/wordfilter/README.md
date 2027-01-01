# wordfilter example

Preview: this API can still change.

A moderator in one handler: `#[orewyn::moderate]` gets every text that a player types. It censors the words of `config.toml` in chat, signs, books and item names, and refuses them everywhere else.

```
cargo orewyn build      # the package is target/orewyn/<name>.wasm
cargo orewyn test       # builds, then runs tests/ with the harness
cp target/orewyn/<name>.wasm <instance>/plugins/   # install it
```

The [moderation guide](../../../docs/guides/sdk/moderation.md) explains it.
