# Milestone: Slime

This is the prompt for the Slime milestone. It follows the roadmap entry "Slime". A seed jar keeps last year's seeds ready to sow.

Status: built on 2026-12-22; "Slime maps from current tools load and save" was verified on 2026-12-25 against the library of AdvancedSlimePaper ([ADR-0309](../adr/ADR-0309-the-slime-format-checked-against-the-tool.md)). Maps of older Minecraft versions, 1.18 to 1.21 in Slime versions 12 and 13, load ([ADR-0310](../adr/ADR-0310-slime-maps-of-older-minecraft.md)). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the Slime milestone of orewyn, on top of the Polar milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a world or template is stored in the Slime format, so minigame maps from Paper servers work.

Project context:

- Slime comes from Hypixel. The SlimeWorldManager family of tools extended it; [AdvancedSlimePaper](https://github.com/InfernalSuite/AdvancedSlimePaper) is a current one. Its `SLIME_FORMAT` file describes version 13 (checked on 2026-12-21) and lists the changes since version 1, but not the older layouts.

## Can start

- After step 3 of the Polar milestone (the shared converter, zstd and file modules). It does not need the Polar format itself.

## Scope

In scope:

- `slime:storage`, native: read the versions in wide use, write the newest.
- Slime in the shared converter. Everything the file holds: entities, block entities, POI, scheduled ticks and custom data.

Out of scope:

- Contract changes. The plugins that manage Slime worlds on Paper.

## Design and rules

- Choose the versions from what current tools write; record them. AdvancedSlimePaper is GPL-3.0 and orewyn is MIT: write from the format description and from files, and do not port its code.
- The description contradicts itself on the order of the block tick and fluid tick parts. Settle it with a file from the tool, and record the result.
- Parts behind unknown flags are kept and written back unchanged.
- Old data versions go through the upgrade contract. Data from before 1.18 is refused, as in the world upgrades milestone.
- Limits and a fuzz target.

## Shared and reused code

Reuse:

- The conformance suite of the API freeze milestone. From the Polar milestone: the converter, the in-memory whole-world store, the zstd module, the storage benchmark.
- `orewyn-anvil`'s NBT conversion (`convert`): Slime keeps block states, biomes and heightmaps as vanilla NBT. Make the parts it needs public instead of copying them.
- `vanilla:upgrade` (the world upgrades milestone) and `cargo xtask fuzz` (the security review milestone).

Build for later:

- One small reader module for each format version over a shared chunk step, so a new Slime version adds a file.

## Testing

Integration tests assert what a client observes.

- Maps written by a current Paper tool load; orewyn's files load there (by hand). Round trip through Anvil.

## Benchmarks

- As in the Polar milestone.

## Docs and decisions

- `docs/design/worlds.md`, `docs/guides/worlds.md`.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Slime maps from current tools load and save.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR with the versions. 2. Reader. 3. Writer and converter.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
