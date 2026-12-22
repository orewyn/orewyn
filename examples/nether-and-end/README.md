# Nether and End

The vanilla overworld, with a Nether and an End in the same save. `vanilla:nether` and `vanilla:end` are not built yet, so both use the flat world of the `example:flat` generator plugin. There are no portals: a plugin moves players between worlds ([worlds](../../docs/guides/worlds.md#add-a-nether-world)).

From the repository root:

```sh
cargo xtask plugins
mkdir -p examples/nether-and-end/plugins
cp plugins/target/packages/loam_example_flat.wasm examples/nether-and-end/plugins/
cd examples/nether-and-end
../../target/release/loam-server
```
