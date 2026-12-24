# i0698. Stale vanilla data is refused

Status: accepted

## Context

`data/vanilla/` is not in git ([ADR 0012](0012-vanilla-data-not-committed.md)). A change to `extract-data` makes the data of every other checkout stale, and tests then fail as if the code were wrong.

## Decision

`extract-data` writes `data/vanilla/<version>/extraction.sha256` last: the SHA-256 of the files that decide what it writes (`src/bin/xtask/extract_data/`, the Java report classes it runs and `schema/java/registries.toml`). The library embeds the same files, and `orewyn::extraction::check` refuses data whose recorded hash is absent or differs. An instance calls it at start; the loaders of the block registry, the worldgen files, the loot data, the advancements and the damage types call it too, so that unit tests see the same message.

A hash, not a version number: nobody has to remember to bump it. A test fails when a new source of the extraction is not in the list.

## Consequences

- Any change to those files, a comment too, asks every checkout to run `cargo xtask extract-data` again, and so does the change that adds the check.
- A test that reads a report file directly, without a loader, is not checked itself.
- A folder without `version.json` is not an extraction and passes: its reader reports what is missing.
