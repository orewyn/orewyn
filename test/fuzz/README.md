<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-fuzz

Purpose: fuzz targets for the generated packet codecs, one for each state and direction, and for the plugin manifest. Each target reads a VarInt packet ID and a body. Decoding must never panic, and a body that decodes must re-encode to bytes that decode and encode to the same bytes.

Run the targets (needs nightly: `rustup toolchain install nightly` and `cargo install cargo-fuzz --locked`):

```sh
cargo xtask fuzz                                   # every target, 60 s each
cargo xtask fuzz --seconds 600 play_serverbound    # the named targets
```

The command takes the target names from `fuzz_targets/`, runs them one at a time with one job, and fails if a target crashes or does not build. It passes `-malloc_limit_mb=128`, which fails the run on any single allocation over the limit, which checks that decoders respect their length limits. The crate is not in the main workspace. A new target needs a file in `fuzz_targets/` and a `[[bin]]` entry in `Cargo.toml`.

For a crash, the input is in `artifacts/<target>/`. Minimise it with `cargo +nightly fuzz tmin <target> <input>`, then add a regression test to the owning crate before the fix.

The manifest targets (`manifest`, `manifest_section`, `manifest_package`) fuzz `orewyn::plugin`: any text or bytes must parse or fail with an error, never panic.

Since 0.6.0: `link_reader` fuzzes what a link reads from a peer: `orewyn::net::link`'s frames, handshake and token parser. `link_messages` fuzzes the messages between a proxy and a game instance.

Since 0.0.5: `replay_file` fuzzes the reader of replay files (any bytes are an error or a file, never a panic) and `scenario_parse` fuzzes the scenario and behaviour parsers of `orewyn-bench`. `snbt` fuzzes the reader of NBT written as text, which `setblock` and `fill` take from their sender.

Since 0.8.1: `slime_world` fuzzes the reader of Slime worlds, both as a file and behind the compression.
Since 0.8.2: `linear_region` fuzzes the Linear reader, both layouts behind their signatures.

Since 0.8.0: `polar_file` fuzzes the Polar reader (any bytes are an error or a world that can be written and read again).

Since 0.7.0: `management_message` fuzzes what `orewyn::net` reads from a management client: any text is a request, an error or a close, never a panic.
