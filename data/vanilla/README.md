# Vanilla data

This directory holds data from Minecraft, owned by Mojang (see [NOTICE](NOTICE)). It is not in git. Create it with:

```sh
cargo xtask extract-data
```

The task needs Java 25 or newer and network access. It downloads the official server jar, checks its SHA-1, runs the vanilla data generator and writes `data/vanilla/<version>/`. See [ADR 0012](../../docs/adr/0012-vanilla-data-not-committed.md).
