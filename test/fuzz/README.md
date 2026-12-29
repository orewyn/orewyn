<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-fuzz

Purpose: fuzz targets for the readers of outside bytes: the generated packet codecs, one for each state and direction, the plugin manifest, config files and the files of a world. Each packet target reads a VarInt packet ID and a body. Decoding must never panic, and a body that decodes must re-encode to bytes that decode and encode to the same bytes.

Run the targets (needs nightly: `rustup toolchain install nightly` and `cargo install cargo-fuzz --locked`):

```sh
cargo xtask fuzz                                   # every target, 60 s each
cargo xtask fuzz --seconds 600 play_serverbound    # the named targets
```

The command takes the target names from `fuzz_targets/`, runs them one at a time with one job, and fails if a target crashes or does not build. It passes `-malloc_limit_mb=128`, which fails the run on any single allocation over the limit, which checks that decoders respect their length limits. The first build takes about 10 GB of memory and about 17 minutes on 4 cores; later targets reuse it. The command passes `--codegen-units 16` to `cargo fuzz`, whose default of one unit needs more than 15 GB for the `orewyn` library. Pass the same flag when you call `cargo fuzz` yourself (`tmin` too), or it builds everything again with one unit.

The crate is not in the main workspace, so `cargo xtask check` builds every target with the stable toolchain (`cargo check --bins`) after a change to `crates/`, `test/fuzz/`, a `Cargo.*` file or the toolchain ([ADR-0647](../../docs/adr/ADR-0647-the-check-builds-every-fuzz-target.md)). A new target needs a file in `fuzz_targets/` and a `[[bin]]` entry in `Cargo.toml`.

For a crash, the input is in `artifacts/<target>/`. Minimise it with `cargo +nightly fuzz tmin --codegen-units 16 <target> <input>`, then add a regression test to the owning crate before the fix.

The manifest targets (`manifest`, `manifest_section`, `manifest_package`) fuzz `orewyn::plugin`: any text or bytes must parse or fail with an error, never panic.

`link_reader` fuzzes what a link reads from a peer: `orewyn::net::link`'s frames, handshake and token parser. `link_messages` fuzzes the messages between a proxy and a game instance.

`replay_file` fuzzes the reader of replay files (any bytes are an error or a file, never a panic). `snbt` fuzzes the reader of NBT written as text, which `setblock` and `fill` take from their sender. `stored_nbt` fuzzes the reader of NBT from world and data files and checks that nothing decodes past its memory budget.

`slime_world` fuzzes the reader of Slime worlds, both as a file and behind the compression.
`linear_region` fuzzes the Linear reader, both layouts behind their signatures.

`prepared_file` fuzzes the reader of the prepared data file, and the decoder of its block registry section.

`polar_file` fuzzes the Polar reader (any bytes are an error or a world that can be written and read again).

`structure_file` fuzzes the readers of structure templates and schematics (NBT, gzip NBT and JSON). `chunk_codec` fuzzes what reads a stored chunk past NBT: the chunk model, entities and points of interest.

`data_pack` fuzzes what an instance reads from data packs, as a folder and as a zip: functions, function tags, test instances, test environments, structures, `pack.mcmeta` and `level.dat`.

`world_files` fuzzes the files of a world past NBT: `level.dat`, the world generation settings, player data, saved data, maps, statistics and advancements. `server_properties` fuzzes the import of `server.properties`, and `upgrade_nbt` the upgrade of old chunks, `level.dat`, block entities and entities.

`frame_decode` fuzzes the frame and compression decoder, `rcon_packet` the RCON packet reader and `session_answer` the readers of the answers of the session, discovery and profile services. `template_pool` fuzzes the template pools and templates that a jigsaw block reads from data packs.

`management_message` fuzzes what `orewyn::net` reads from a management client: any text is a request, an error or a close, never a panic.

`processor_list` fuzzes the processor lists of data packs, `access_lists` the operator, allow and ban lists, and `management_client` the handshake, messages and parameters of a management client.

`plugin_settings` fuzzes the readers of the JSON, TOML and YAML files of a plugin's folder.

`plugin_http` fuzzes the HTTP listener of the plugins (the bytes of a client and the response of a plugin), `fetched_answer` the answer to a request that a plugin sends, and `backup_restore` the manifest of a backup that is restored.
