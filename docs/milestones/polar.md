# Milestone: Polar

This is the prompt for the Polar milestone. It follows the roadmap entry "Polar". A seed packet holds a whole garden in a small flat space.

Status: started. `polar:storage`, the converter and templates from Polar are built; `orewyn-anvil` below is now the module `anvil` of `orewyn-storage`. Older Polar versions are read with upgrades, tested with a file that a release of the reference implementation wrote for each version ([#304](https://github.com/orewyn/orewyn/issues/304)); its release 1.17.1 read a version 8 file of orewyn by hand. Planned on 2026-12-21, before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the Polar milestone of orewyn, on top of the API freeze milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a world or template is stored in the Polar format, loaded into memory, as a storage provider under the frozen contract.

Project context:

- Templates and copy-on-write exist since [temporary worlds](temporary-worlds.md). Polar is a compact format for small worlds, made by Hollow Cube for Minestom. The whole world is in one file and is loaded at once.
- The specification is [FORMAT.md](https://github.com/hollow-cube/polar/blob/main/FORMAT.md) in the reference implementation, which is MIT. On 2026-12-21 it is titled v1.0 and is behind the code: the code writes version 8, with a data version field and block-level biomes that the document does not show.

## Can start

- After the API freeze milestone.

## Scope

In scope:

- `polar:storage`, native: read and write; templates from it.
- The shared converter, first from Anvil to Polar and back.
- Older Polar versions that the reference implementation reads, and data version upgrades through the internal trait `WorldUpgrader`. Data from before 1.18 is refused, as in the world upgrades milestone.

Out of scope:

- Contract changes. Entities that the format does not hold.

## Design and rules

- Write from the specification and, where it is behind, from the MIT reference reader; keep its copyright notice for any code taken from it. Record the commit and the format version. Refuse a newer version with its number.
- The format has no field for entities or scheduled ticks, only opaque user data for the world and each chunk. orewyn keeps user data unchanged. The converter reports what it cannot hold, and does not drop it in silence.
- The reader has limits and a fuzz target.

## Shared and reused code

Reuse:

- The storage conformance suite of the API freeze milestone and the template tests and `world-template-copies` scenario of the temporary worlds milestone.
- The palettes, light and `codec` limits of `orewyn-world`; NBT of `orewyn-protocol`, as `orewyn-anvil` does; `orewyn-anvil` as one end of the converter.
- `vanilla:upgrade` (the world upgrades milestone) for old data, and `cargo xtask fuzz` (the security review milestone).

Build for later:

- One converter, `orewyn convert`, from any storage provider to any other through the chunk model, as pool jobs: progress, resume, and a report of what the target cannot hold. The Slime and Linear milestones add a provider and no converter code.
- One in-memory whole-world store (load a file into chunks, write it whole to a temporary file and rename), which Slime uses. The atomic file write also serves Linear.
- One bounded zstd reader and writer, with the dependency chosen once in an ADR.
- The storage benchmark (size, load, save, memory) with the provider as its parameter.

## Testing

Integration tests assert what a client observes.

- A file from the reference implementation loads; orewyn's file loads there (by hand).
- Anvil to Polar to Anvil keeps the blocks. A template in Polar passes the tests of the temporary worlds milestone.

## Benchmarks

- Load time, file size and memory against Anvil.

## Docs and decisions

- `docs/design/worlds.md`, `docs/guides/worlds.md`.
- Skills: `orewyn-provider` (a storage provider as example).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Polar worlds interoperate with the reference implementation.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR. 2. Reader. 3. The shared converter, zstd and file write modules: the Slime and Linear milestones wait for these. 4. Writer. 5. Templates and numbers.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
