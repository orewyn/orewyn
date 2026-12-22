# Public instance

Online mode on every address, with a cap on connections in total and per address, no hot reload, and no permission that you did not approve. Loam has no gameplay, commands or chat yet ([what works](../../docs/guides/run.md#what-works)).

It uses the `example:status` package to show how approval works. From the repository root:

```sh
cargo xtask plugins
mkdir -p examples/public/plugins
cp plugins/target/packages/loam_example_status.wasm examples/public/plugins/
cd examples/public
../../target/release/loam-server
```

`example:status` and `example:status/frames` ask for no permission, so they start. `example:status/sample` reads player names, so the config approves `host:players/read` for it ([plugin guide](../../docs/guides/plugins.md#approve-permissions)).

Operators go in `ops.json` in this directory, in vanilla's format.
