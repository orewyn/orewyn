# Vanilla data

This directory holds data from Minecraft, owned by Mojang (see [NOTICE](NOTICE)). It is not in git. Create it with:

```sh
cargo xtask extract-data
```

The task needs Java 25 or newer and network access. It downloads the official server jar, checks its SHA-1, runs the vanilla data generator and writes `data/vanilla/<version>/`. See [ADR 0012](../../docs/adr/0012-vanilla-data-not-committed.md).

## Captures

The capture tests check that every packet the vanilla server sends decodes and encodes again to the same bytes. Record a capture with:

```sh
cargo xtask capture --accept-eula
```

The task needs `extract-data` to have run first. It starts the vanilla server in `.cache/capture-<version>/` in offline mode on port 25599, which needs the [Minecraft EULA](https://aka.ms/MinecraftEULA): `--accept-eula` says you accept it. The test client then pings it, logs in, joins and plays for 10 seconds (`--seconds` changes this). Everything the server sends is written to `data/vanilla/<version>/captures/vanilla-server.bin`. `cargo test -p loam-testclient --test captures` reads it.

The recorded traffic is from the vanilla server to Loam's test client, not to a vanilla client: serverbound packets are Loam's own, so only clientbound packets are checked. The file format is described in `crates/loam-testclient/src/capture.rs`.
