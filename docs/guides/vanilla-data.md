# Vanilla data

`data/vanilla/` holds data from Minecraft, owned by Mojang. Nothing in it is in git: the folder exists once you create the data with:

```sh
cargo xtask extract-data
```

The task needs Java 25 or newer and network access. It downloads the official server jar, checks its SHA-1, runs the vanilla data generator and writes `data/vanilla/<version>/`, with a `NOTICE` beside it that says the data is Mojang's. See [ADR 0012](../adr/0012-vanilla-data-not-committed.md) and [ADR 0664](../adr/0664-nothing-under-data-vanilla-is-tracked.md).

## Stale data

`extract-data` records which extraction wrote the data, in `data/vanilla/<version>/extraction.sha256`. When a later change to the extraction makes the data old, an instance and the tests that load it fail with a message that says to run `cargo xtask extract-data` again ([ADR i0698](../adr/i0698-stale-vanilla-data-is-refused.md)).

## Structure templates

The data generator does not write the structure templates. `extract-data` unpacks `data/minecraft/structure` from the server jar and converts each `.nbt` file to JSON next to it ([ADR 0211](../adr/0211-structure-templates-are-extracted-as-json.md)).

## Advancements

`extract-data` also copies `data/minecraft/advancement`, which `orewyn::vanilla::progress` reads.

## Light data

`extract-data` also writes two things that the data generator does not: `reports/light.json`, the emission, dampening and face shapes of every block state (from `crates/orewyn/java/LightReport.java`), and `light-oracle/`, random worlds lit by the vanilla light engine, before and after random block changes (from `crates/orewyn/java/LightOracle.java`). `orewyn::vanilla::light` reads the first and its tests compare with the second ([ADR 0112](../adr/0112-the-vanilla-light-engine-and-its-oracle.md)).

## Loot data

`extract-data` also writes what the loot engine reads: `data/minecraft/loot_table/`, `predicate/` and `recipe/`, and `reports/items/`, the default components of every item. `orewyn::vanilla::loot` reads them ([loot](../design/loot.md)).

## Captures

The capture tests check that every packet the vanilla server sends decodes and encodes again to the same bytes. Record a capture with:

```sh
cargo xtask capture --accept-eula
```

The task needs `extract-data` to have run first. It starts the vanilla server in `.cache/capture-<version>/` in offline mode on port 25599, which needs the [Minecraft EULA](https://aka.ms/MinecraftEULA): `--accept-eula` says you accept it. The test client then pings it, logs in, joins and plays for 10 seconds (`--seconds` changes this). Everything the server sends is written to `data/vanilla/<version>/captures/vanilla-server.bin`. `cargo test -p orewyn --test it captures` reads it.

The recorded traffic is from the vanilla server to orewyn's test client, not to a vanilla client: serverbound packets are orewyn's own, so only clientbound packets are checked. The file format is described in `crates/orewyn/src/tools/testclient/capture.rs`.
