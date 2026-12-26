# Milestone: Linear

This is the prompt for the Linear milestone. It follows the roadmap entry "Linear". A root cellar stores a large harvest in a small cool room.

Status: built on 2026-12-23 ([ADR-0251](../adr/ADR-0251-linear-region-files.md)): `linear:storage`, the converter and kill tests are in, and the reference tools read its files. A conversion to or from Linear that is killed and run again gives the same files and chunks as one that was not (the region files differ in their write times). A version 2 document exists now (`LINEARv2.md`), and Linear is a region format of `orewyn::storage::anvil`, not a crate beside `orewyn-anvil`. Planned on 2026-12-21. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the Linear milestone of orewyn, on top of the Slime milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a large survival world is stored in Linear region files at a fraction of the size of Anvil.

Project context:

- Linear stores the raw chunk NBT of a region in one file and compresses it with zstd: version 1 as one stream, version 2 in groups of chunks.
- The [tools of its author](https://github.com/xymb-endcrystalme/LinearRegionFileFormatTools) are BSD-2-Clause, which orewyn accepts (`deny.toml`). Version 1 is documented in `LINEAR.md` on their `linearv2` branch (checked on 2026-12-21). No document of version 2 was found, only code.
- The author reports about half the size of Anvil for the overworld. Measure our own number.

## Can start

- After step 3 of the Polar milestone (the shared converter, zstd and file modules). It does not need the Slime milestone.

## Scope

In scope:

- `linear:storage`, native: read and write, with `level.dat` and entity and POI data as Anvil has them.
- Linear in the shared converter, resumable on a large world.

Out of scope:

- Contract changes. Data packs, player data and other files of the world folder: they stay as they are.

## Design and rules

- A region file is written whole, to a temporary file and renamed, so a crash leaves the old one. `save` returns only when its chunks are on disk, as the contract says; group the chunks of a region into one save.
- Changing one chunk rewrites its region. Regions held in memory for this have a bound; report the memory and the bytes written for each saved chunk.
- Choose the format version to write at start and record why. Read both versions if files of both are in use.

## Shared and reused code

Reuse:

- The conformance suite of the API freeze milestone. From the Polar milestone: the converter with its resume, the zstd module, the atomic file write, the storage benchmark.
- `orewyn-anvil` for the world folder, `level.dat`, `session.lock` and chunk NBT (`WorldFolder`, `SessionLock`, `ChunkCodec`): Linear replaces only the region file. Put a region-file trait between them, with Anvil and Linear as its two implementations.
- The `kill -9` test of `orewyn-anvil` (`tests/crash.rs`), made generic over that trait.

Build for later:

- The region-file trait. No later milestone before the stable release needs more from here.

## Testing

Integration tests assert what a client observes.

- Convert the reference world and back with the same chunks. `kill -9` during a save leaves a readable file.
- A file from the reference tools loads, and orewyn's file loads there (by hand).

## Benchmarks

- Size, save time, load time and memory against Anvil on a large world.

## Docs and decisions

- `docs/design/worlds.md`, `docs/guides/worlds.md` (when to use it).
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] A survival world runs on Linear with no data loss under kill tests.
- [ ] The size saving is published.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR. 2. Reader. 3. Writer and flush. 4. Converter.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
