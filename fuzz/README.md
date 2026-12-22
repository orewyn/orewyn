# loam-fuzz

Purpose: fuzz targets for the generated packet codecs, one for each state and direction, and for the plugin manifest. Each target reads a VarInt packet ID and a body. Decoding must never panic, and a body that decodes must re-encode to bytes that decode and encode to the same bytes.

Run one target (needs nightly and `cargo install cargo-fuzz`):

```sh
cd fuzz
cargo +nightly fuzz run play_serverbound -- -max_total_time=60 -malloc_limit_mb=128
```

`-malloc_limit_mb` fails the run on any single allocation over the limit, which checks that decoders respect their length limits. The crate is not in the main workspace.

The manifest targets (`manifest`, `manifest_section`, `manifest_package`) fuzz `loam-plugin`: any text or bytes must parse or fail with an error, never panic.

Since 0.0.5: `replay_file` fuzzes the reader of replay files (any bytes are an error or a file, never a panic) and `scenario_parse` fuzzes the scenario and behaviour parsers of `loam-bench`.

Since 0.8.0: `polar_file` fuzzes the Polar reader (any bytes are an error or a world that can be written and read again).
