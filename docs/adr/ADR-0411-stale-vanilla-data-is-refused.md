# ADR-0411. Stale vanilla data is refused

## Context

`data/vanilla/` is not in git ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)), so a change to `extract-data` makes other checkouts stale and their tests fail as if the code were wrong. A hash needs no one to bump a version number.

## Decision

- `extract-data` writes `data/vanilla/<version>/extraction.sha256` last: the SHA-256 of the files that decide what it writes (`src/bin/xtask/extract_data/`, the Java report classes it runs and `schema/java/registries.toml`).
- The library embeds the same files, and `orewyn::extraction::check` refuses data whose recorded hash is absent or differs. An instance calls it at start, and so do the loaders of the block registry, the worldgen files, the loot data, the advancements and the damage types.
- A test fails when a source of the extraction is not in the list.

## Consequences

- Any change to those files, a comment too, asks every checkout to run `cargo xtask extract-data` again.
- A test that reads a report file without a loader is not checked.
- A folder without `version.json` is not an extraction and passes: its reader reports what is missing.
