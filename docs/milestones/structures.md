# Milestone: structures

This is the prompt for the structures milestone. It follows the roadmap entry "Structures: villages, strongholds, fortresses, end cities". A trellis is the frame that a garden builds on: structures are what players build their journeys around.

Status: in progress (planned on 2026-12-21). Starts, references, terrain adaptation, jigsaw assembly and the piece interface are built, in all three dimensions. Jigsaw structures place their blocks (the five villages, pillager outposts, ancient cities, trail ruins, trial chambers and the 18 abandoned camps match vanilla), and so do ocean monuments, ocean ruins, shipwrecks and buried treasure, strongholds and mineshafts, Nether fortresses, bastion remnants, nether fossils, woodland mansions and end cities, and desert pyramids, jungle temples, swamp huts, igloos and ruined portals. The lookup for plugins is built. Closed on 2026-12-23 with [known gaps](../design/roadmap.md#known-gaps-of-the-worlds-milestones): structures spawn no mobs, and a few blocks differ.

---

You are a senior Rust engineer. You build the structures milestone of Orewyn, on top of the End milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: with `generate-structures` on, every chunk in the overworld, the Nether and the End matches vanilla for the same seed, structures included. After this milestone, Tier 1 world generation is complete.

Project context:

- The overworld, Nether and End milestones generate all three dimensions without structures, against reference chunks recorded with `generate-structures=false`.
- In vanilla, structures touch generation in four places: structure starts (where each structure is and what it is made of), references in nearby chunks, terrain adaptation around some structures (the beardifier, inside the noise step), and the pieces themselves, placed in the features step.
- Vanilla's structures are data: structure sets, structures, template pools and processors in the worldgen data, and structure templates (`.nbt`) in the jar.

## Can start

- The framework (steps 1 to 3 below) after track E of the overworld milestone. Each structure after the framework, and after the dimension it lives in (the Nether milestone for the Nether, the End milestone for the End). Overworld structures can start before those two milestones are done.
- Different structures touch different modules, so several threads can build them in parallel once the framework is in.

## Scope

In scope:

- The `structures` world key (default true), and the matching reference set `structures` for each dimension, recorded with `generate-structures=true`.
- Structure sets and placements: random spread (with its salt, spacing, separation and spread type), concentric rings (strongholds), exclusion zones, frequency reducers.
- Structure starts and references in chunk data, read and written by `vanilla:anvil` as vanilla does.
- Terrain adaptation (beard thin, beard box, bury, encapsulate) in the noise step.
- Jigsaw structures: template pools, processors, the jigsaw assembly with its depth and size limits, and every jigsaw structure vanilla has (villages, pillager outposts, bastions, ancient cities, trail ruins, trial chambers).
- Piece-based structures: strongholds, Nether fortresses, mineshafts, ocean monuments, woodland mansions, end cities and ships, desert and jungle temples, swamp huts, igloos, shipwrecks, ocean ruins, ruined portals, buried treasure, nether fossils.
- Structure templates read from the vanilla jar data by `cargo xtask extract-data` (never committed).
- Block entities in structures as data: chest loot table references, spawner settings, signs.
- The structure lookup that later commands and items need: `nearest(world, structure, position, radius) -> option<position>`, as a host service.

Out of scope:

- Filling loot (the loot and stations milestone); chests keep their loot table reference until a player opens them.
- Mobs in structures (villagers, guardians, shulkers, the illager patrols) (the entities and mobs milestones). `ponytail:` the entities that structure generation would spawn are dropped, and the drop is logged at debug level. Upgrade path: the entity framework in the entities milestone adds a hook for them.
- `/locate` and eyes of ender: the command belongs to the chat and commands milestone and the item later; both use the lookup above.

The roadmap names four structures (villages, strongholds, fortresses, end cities). The goal of matching every chunk needs all of them, so this prompt lists all. The four named ones come first.

## Order

1. Structure starts and placement for every structure set, checked against the start positions in the reference chunks, before any piece is built.
2. Terrain adaptation, checked against the `structures` set with all pieces removed from both sides of the comparison.
3. The jigsaw assembly and template placement, with processors.
4. Villages, strongholds, Nether fortresses, end cities (the roadmap's four).
5. The other structures, in the order of how many reference chunks each fixes.

## Testing

Integration tests assert what a client observes.

- For each reference seed and dimension, a test client at the position of a village, a stronghold, a fortress and an end city sees the reference blocks.
- With `structures = false`, the parity sets of the overworld, Nether and End milestones still pass.
- The parity check runs a sample of each `structures` set in `cargo xtask check` (not `--fast`); `cargo xtask parity --set structures --full` runs them all.
- The structure lookup returns the reference positions of the nearest village and stronghold for three seeds.
- A world saved by Orewyn with structures opens in vanilla, and vanilla's `/locate` finds the same structures.

## Benchmarks

- `world-explore` with structures on. The extra cost per chunk goes in [performance](../design/performance.md).

## Docs and decisions

- Update `docs/design/worlds.md` (structures), `docs/design/parity.md` (the `structures` sets; Tier 1 world generation complete), `docs/guides/worlds.md` (the `structures` key), `README.md`, `docs/design/roadmap.md` (mark done when it is), `cargo xtask docs`.
- Update `docs/glossary.md`: structure, structure start, piece, jigsaw.
- An ADR for each decision. At least: all structures in this milestone, dropped structure entities, the lookup as a host service.

## Acceptance criteria

- [x] `cargo xtask check` passes, with the structure parity samples. Proof: [every check on main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135): lint and every test, with the recordings required. The samples are in Fallow, with the generator.
- [ ] The full `structures` sets of all three dimensions pass, apart from listed load-order chunks. Open in [orewyn/fallow#401](https://github.com/orewyn/fallow/issues/401): [17 of 154 recordings differed](https://github.com/orewyn/fallow/issues/401#issuecomment-8172158637). Their bugs are fixed, and the sets have not run again since.
- [ ] Villages, strongholds, fortresses and end cities match vanilla, and so does every other vanilla structure. Open in [orewyn/fallow#401](https://github.com/orewyn/fallow/issues/401) and [orewyn/fallow#348](https://github.com/orewyn/fallow/issues/348).
- [x] The structure lookup works (`crates/orewyn/tests/it/harness/structures.rs`: the nearest villages and the stronghold of three seeds, as `/locate` of the vanilla server answered).
- [x] Docs, ADRs and the glossary are updated as listed. Checked on 2027-01-02: the guides, terms and records are there. Design pages have since been split and merged by topic.

## How to work and report

Follow the order above. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. This milestone covers every vanilla structure, not only the four the roadmap names, because chunk parity needs all of them. If the owner prefers the four now and the rest later, split step 5 into its own milestone.
