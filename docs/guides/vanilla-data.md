# Vanilla data

`data/vanilla/` holds data from Minecraft, owned by Mojang. Nothing in it is in git and no release holds it: the folder exists once you create the data. With a released program, in the folder that the instance runs in:

```sh
orewyn extract-data
```

In a checkout:

```sh
cargo xtask extract-data
```

Both need a JDK 25 or newer and network access. They download the official server jar, check its SHA-1, run the vanilla data generator and write `data/vanilla/<version>/`, with a `NOTICE` beside it that says the data is Mojang's. The server jar and what it unpacks stay in `.cache/`, which you can delete. See [ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md), [ADR-0238](../adr/ADR-0238-nothing-under-data-vanilla-is-tracked.md) and [ADR-3470](../adr/ADR-3470-a-released-program-extracts-its-own-vanilla-data.md).

`orewyn extract-data` takes the release of Minecraft that the program is made for, and writes into the `data-dir` of `orewyn.toml` when there is one (`--config <file>` names another file). It needs the [Minecraft EULA](https://aka.ms/MinecraftEULA): `--accept-eula` accepts it, so does `eula=true` in `./eula.txt`, and at a terminal it asks. `--java <path>` or `JAVA` names the Java. `cargo xtask extract-data` takes the latest release, or `--version <id>`.

## Stale data

`extract-data` records which extraction wrote the data, in `data/vanilla/<version>/extraction.sha256`. When a later change to the extraction makes the data old, an instance and the tests that load it fail with a message that says to run `orewyn extract-data` again ([ADR-0411](../adr/ADR-0411-stale-vanilla-data-is-refused.md)).

## Prepared data

A start makes its tables from the JSON files and keeps them in `data/vanilla/<version>/prepared.bin`, so that the next start does not parse them again ([ADR-2971](../adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)). The block registry, the advancement files, what the loot tables are made from, and what items, paintings and villager trades take from the data are in it so far. The instance makes the file again by itself after an update of Orewyn or a new extraction, and when the file is damaged. If it cannot write the folder, it warns and starts.

Delete `prepared.bin` after you edit a file under `data/vanilla/<version>/` by hand: the instance does not see the edit. A data pack is always read, so prefer one. The file is Mojang's data in another form: do not ship it.

## Structure tags

Structures are not in a synchronized registry, so no client gets their tags. `extract-data` copies `data/minecraft/tags/worldgen/structure`, and a plugin reads it through `host:vanilla-data` to answer `/locate structure #minecraft:village`.

## Structure templates

The data generator does not write the structure templates. `extract-data` unpacks `data/minecraft/structure` from the server jar and converts each `.nbt` file to JSON next to it ([ADR-0160](../adr/ADR-0160-structure-templates-are-extracted-as-json.md)).

## Advancements

`extract-data` also copies `data/minecraft/advancement`, which `orewyn::vanilla::progress` reads.

## Light data

`extract-data` also writes two things that the data generator does not: `reports/light.json`, the emission, dampening and face shapes of every block state (from `crates/orewyn/java/LightReport.java`), and `light-oracle/`, random worlds of the overworld, the Nether and the End lit by the vanilla light engine, before and after random block changes (from `crates/orewyn/java/LightOracle.java`). `orewyn::vanilla::light` reads the first and its tests compare with the second ([ADR-0090](../adr/ADR-0090-the-vanilla-light-engine-and-its-oracle.md)).

## Loot data

`extract-data` also writes what the loot engine reads: `data/minecraft/loot_table/`, `predicate/` and `recipe/`, and `reports/items/`, the default components of every item. `orewyn::vanilla::loot` reads them ([loot](../design/loot.md)).

It writes `data/minecraft/trial_spawner/` too, the configs that trial spawners name. Orewyn does not run trial spawners: a plugin reads them through `host:vanilla-data`.

## Captures

The capture tests check that every packet the vanilla server sends decodes and encodes again to the same bytes. Record a capture with:

```sh
cargo xtask capture --accept-eula
```

The task needs `extract-data` to have run first. It starts the vanilla server in `.cache/capture-<version>/` in offline mode on port 25599, which needs the [Minecraft EULA](https://aka.ms/MinecraftEULA): `--accept-eula` says you accept it, and so does `eula=true` in the `eula.txt` of the folder you run the task from. Without either, the task stops ([ADR-2820](../adr/ADR-2820-eula-txt-accepts-the-eula.md)). The test client then pings it, logs in, joins and plays for 10 seconds (`--seconds` changes this). Everything the server sends is written to `data/vanilla/<version>/captures/vanilla-server.bin`. `cargo test -p orewyn --test it captures` reads it.

The recorded traffic is from the vanilla server to Orewyn's test client, not to a vanilla client: serverbound packets are Orewyn's own, so only clientbound packets are checked. The file format is described in `crates/orewyn-testclient/src/capture.rs`.
