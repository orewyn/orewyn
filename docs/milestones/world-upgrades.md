# Milestone: world upgrades

This is the prompt for the world upgrades milestone. It follows the roadmap entry "World upgrade foundation for older Anvil data". A graft joins old rootstock to new growth: an old world keeps its roots and grows on in the new version.

Status: implemented on 2026-12-21. Known differences from vanilla: [ADR-0113](../adr/ADR-0113-where-an-upgraded-world-differs-from-vanillas.md).

---

You are a senior Rust engineer. You build the world upgrades milestone of Orewyn, on top of the overworld milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: an admin opens a world saved by an older Java version, and Orewyn upgrades each chunk to the current DataVersion as it loads, with the same result as the vanilla server's upgrade. The upgrade is a foundation, so `vanilla:anvil` stays a reader and writer of the current format only ([worlds](../design/worlds.md)).

Project context:

- The overworld milestone built `vanilla:anvil`, which refuses a chunk with another DataVersion and names this milestone in the message.
- Vanilla upgrades data with a chain of fixers keyed by DataVersion (its DataFixerUpper schemas). It upgrades a chunk when it loads, and `--forceUpgrade` upgrades a whole world at once.
- Since 1.18 (DataVersion 2860) the overworld is 384 blocks high and chunks are stored without the old `Level` wrapper. Chunks from before 1.18 also need blending with new terrain at their borders, which is generation work.

## Can start

- After track C (Anvil) and track 0 (the chunk model) of the overworld milestone. It runs in parallel with the Nether, End and temporary worlds milestones: it touches a new crate and one hook in `vanilla:anvil`.

## Scope

In scope:

- An engine contract `orewyn:world-upgrade/api` (engine, shared): `upgrade(kind, data-version, nbt) -> result<nbt, string>` for chunk, `level.dat` and block entity data. `vanilla:anvil` calls it for data older than the current DataVersion.
- `vanilla:upgrade`: native, the fixers from DataVersion 2860 (1.18) to the current one, for chunks, block states, biomes, block entities, heightmaps, light and `level.dat`.
- Upgrade on load, and `orewyn upgrade --config orewyn.toml --world <id>` to upgrade a whole world ahead of time, as a pool job with progress in the log.
- Reference upgrades recorded from the vanilla server and the parity check against them.

Out of scope:

- Data older than 1.18. `ponytail:` such a chunk is refused with a message that names the oldest supported version and how to upgrade it with the vanilla server first. Upgrade path: the pre-1.18 fixers and blending, in a later milestone the owner places.
- Entity, POI, player and statistics data (entities come in the entities milestone; their upgrade with them).
- Downgrades.

## The fixers

- Each fixer is one small module for one DataVersion step, named after it, so that a new vanilla version adds files and changes none. A fixer list in DataVersion order is the only shared table.
- Block state and biome renames come from tables built at start from the vanilla data where vanilla's data generator gives them, and from small committed tables (Orewyn's own work, not Mojang data) where it does not. Each table entry names the DataVersion it comes from.
- Unknown keys pass through unchanged, as in the overworld milestone.
- A fixer that fails names the chunk, the DataVersion step and the key.
- Upgraded chunks are written back in the current format at the next save. The original region file is kept as a backup until a full upgrade of the world finishes, unless `worlds.keep-upgrade-backup = false`.

## Reference upgrades

`cargo xtask reference-upgrades`:

- Downloads vanilla server jars for a fixed list of older versions (at least 1.18.2, 1.19.4, 1.20.6, 1.21.1 and the last version before the current one), from Mojang's manifest, checked by SHA-1, into `.cache/`.
- With each, generates a fixed set of chunks for a fixed seed, then upgrades a copy of that world with the current jar's `--forceUpgrade`.
- Keeps both: the old world as input, vanilla's upgraded world as the expected output, in `data/vanilla/<version>/reference/upgrade/<old-version>/`.
- Old versions need older Java versions. The tool looks for each one it needs and says which are missing; the parity check skips a version whose reference is missing and says so.

## Testing

Integration tests assert what a client observes.

- For each old version, Orewyn opens the old world; a test client sees the same blocks, biomes and light as in vanilla's upgraded world.
- Upgraded chunks, saved and read again, equal vanilla's upgraded NBT, except keys that vanilla adds and Orewyn documents as different (listed in the ADR).
- A pre-1.18 chunk is refused with the message.
- `orewyn upgrade` upgrades every chunk, keeps the backup, and a second run changes nothing.
- A world with no upgrade provider and old chunks stops loading with the message of the overworld milestone.
- Property test: an upgrade from version N to current equals N to M, then M to current, for every M on the chain.
- Fuzz target: the upgrade of random NBT never panics.

## Docs and decisions

- Update `docs/design/worlds.md` (the upgrade foundation), `docs/guides/worlds.md` (open an old world, the upgrade command, backups), `README.md`, `docs/design/roadmap.md` (mark done when it is), `cargo xtask docs`.
- Update `docs/glossary.md`: DataVersion, fixer.
- An ADR for each decision. At least: the upgrade contract, 1.18 as the oldest version, the committed rename tables and why they are not Mojang data, the backup.

## Acceptance criteria

- [x] `cargo xtask check` passes, with a sample of the reference upgrades. Proof: [every check on main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135): lint and every test, with the recordings required.
- [x] Worlds from each listed old version open in Orewyn and match vanilla's upgrade. Proof: `crates/orewyn/tests/it/upgrade_world.rs` and `crates/orewyn/tests/it/storage/upgrade_reference*.rs`, on [main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135) with the [recorded worlds](https://github.com/orewyn/orewyn/actions/runs/53173141240) of 1.18.2, 1.19.4, 1.20.6, 1.21.1 and 26.4.
- [x] `orewyn upgrade` upgrades a whole world, with a backup. Proof: `crates/orewyn/tests/it/upgrade_world.rs`.
- [x] Docs, ADRs and the glossary are updated as listed. Checked on 2027-01-02: the guides, terms and records are there. Design pages have since been split and merged by topic.

## How to work and report

1. ADRs. The contract and the hook in `vanilla:anvil`.
2. The reference recorder for one old version.
3. Fixers from the newest old version back to 1.18, one version at a time, each passing its reference before the next.
4. The upgrade command and backups. Docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The oldest supported version is 1.18, because older worlds need blending in the generator and a much longer fixer chain. The owner should say if their own server's world is older.
2. Rename tables that Orewyn writes itself are committed; they are facts about formats, written by Orewyn, not files copied from Mojang. Check with the owner if [ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md) should cover them.
