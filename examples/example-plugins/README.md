# Example plugins

A lobby on a steampunk island in the sky, with a departures menu, a town bell and a countdown clock. Two players who right-click the lamp at the airship dock go to a temporary match world, which unloads when both have left ([more](../../docs/guides/worlds.md#the-example-lobby-a-steampunk-skyport)). The server list shows an animated MOTD and the player names. Offline mode on `127.0.0.1`, for local testing.

From the repository root:

```sh
cargo xtask plugins
mkdir -p examples/example-plugins/plugins
cp plugins/target/packages/loam_example_status.wasm examples/example-plugins/plugins/
cp plugins/target/packages/loam_example_lobby.wasm examples/example-plugins/plugins/
cp plugins/target/packages/loam_example_skyport.wasm examples/example-plugins/plugins/
cd examples/example-plugins
../../target/release/loam-server
```

The config approves each permission and also sets `approve-all-permissions = true`, so the lists keep working if you set it to `false`. See the [plugin guide](../../docs/guides/plugins.md).
