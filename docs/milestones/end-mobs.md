# Milestone: End mobs

This is the prompt for the End mobs milestone. It follows the roadmap entry "End mobs and the dragon fight". The deepest root is the last to be pulled out.

Status: planned on 2026-12-21. End crystals are built (#1279, [design](../design/worlds.md#end-crystals)); travel through end gateways with an exit is built (#1280, [design](../design/worlds.md#end-gateways-adr-0677)); finding and making an exit is a plugin's (#2115); the dragon fight and the rest are not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the End mobs milestone of orewyn, on top of the Nether mobs milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a player can finish the game: go to the End, kill the dragon, open the gateways and return.

Project context:

- The End milestone generates the End and the spike data without the fight's blocks. The fluids and portals milestone built end portals.

## Can start

- After the End and fluids and portals milestones, step 2 of passive mobs and the boss module of Nether mobs (step 3). Endermen come from the hostile mobs milestone, shulkers in end cities need the structures milestone. The region hold (step 1) can start after the entities milestone.

## Scope

In scope:

- Shulkers, endermites (also from ender pearls) and the other End types of the coverage table. Endermen are in the hostile mobs milestone.
- The dragon: phases, flight path, breath, crystals, healing, the boss bar.
- The exit portal, the egg, the gateways and their travel, experience.
- The respawn of the dragon with crystals.
- The fight state in the vanilla save format.

Out of scope:

- Advancements for the fight (the advancements milestone). The credits screen beyond the game event that shows it.

## Design and rules

- The fight is `vanilla:dragon-fight` at world scope: one copy for each End world, also in the performance preset.
- The dragon spans many sections. The fight keeps the central island loaded and in one region while it runs and a player is near, as vanilla keeps its chunks loaded.

## Shared and reused code

Reuse:

- The mob engine and mob test harness of the mob AI milestone, the behaviour library of the passive mobs milestone, and the boss module of the Nether mobs milestone. Shulkers and endermites are one small module each.
- The end spike function in `orewyn-vanilla-gen` (the End milestone), the end portal travel of the fluids and portals milestone, and the projectiles, explosions and experience of the combat and entities milestones.
- The chunk tickets of `orewyn-kernel` `chunks` and the region map of `region`.

Build for later milestones:

- A hold that keeps an area loaded and in one region without a player in it, as a general kernel feature with a limit. Today only players do that ([scopes](../design/plugins.md#parallelism)). The dragon is its first user; the weather and sleep milestone can use it for the remaining vanilla commands (`forceload`).

## Testing

Integration tests assert what a client observes.

- A test client kills the dragon with a test weapon; the portal, egg and first gateway appear; a second kill after respawn gives the next gateway.
- A vanilla save in mid-fight continues.

## Benchmarks

- `dragon`: the fight with 1 to 100 players.

## Docs and decisions

- `docs/design/scopes.md` (the region of the fight), the coverage table.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] The full fight and respawn work and save as vanilla does.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for the fight's region and state. 2. Shulkers and endermites. 3. Dragon. 4. Portal, gateways, respawn.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
