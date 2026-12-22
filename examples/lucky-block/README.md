# Lucky blocks

A flat world with four sponges around the middle. Punch or right-click one and something happens: a pile of gold, flight, a throw into the sky, a glass cage, or nothing. The block is back after 10 seconds. Nobody can change any other block. Offline mode on `127.0.0.1`, for local testing.

From the repository root:

```sh
cargo xtask plugins
mkdir -p examples/lucky-block/plugins
cp plugins/target/packages/loam_example_flat.wasm examples/lucky-block/plugins/
cp plugins/target/packages/loam_example_lucky_block.wasm examples/lucky-block/plugins/
cd examples/lucky-block
../../target/release/loam-server
```

The plugin is [plugins/example/lucky-block](../../plugins/example/lucky-block/src/lib.rs). Its two settings are in the comment at the end of [loam.toml](loam.toml).
