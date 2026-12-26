# Milestone: movement

This is the prompt for the movement milestone. It follows the roadmap entry "Player movement, collision, movement validation". A footpath is where people first walk on the ground: players stop floating through the world and start to walk in it.

Status: planned on 2026-12-21, partly built on 2026-12-23. Built: collision shapes and `vanilla:physics` with fluids, climbing, block effects, elytra and creative flight, the `player-walk` benchmark, movement validation, sending custom payloads, player visibility, game modes, saved player data, and recorded vanilla movement traces (`cargo xtask movement-record`). Open: a session with a vanilla client. Written before the milestones under it were built: check it against what they built, and against the [roadmap](../design/roadmap.md), before you start.

---

You are a senior Rust engineer. You build the movement milestone of orewyn, on top of the structures and client events milestones. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a player in survival or creative walks, jumps, swims, climbs and flies on the blocks of an orewyn world as in vanilla. The instance checks each move and sets the player back when vanilla would.

Project context:

- Players join as spectators ([ADR 0020](../adr/0020-join-as-spectator-in-the-void.md)). Positions are trusted ([ADR 0070](../adr/0070-positions-without-validation.md)).
- [player control](player-control.md) gave plugins setback, game mode and latency. [client events](client-events.md) gave them a cancellable movement event for each move packet, ping and pong, and incoming custom payloads. This milestone builds on these and adds the instance's own check.
- The worlds milestones give worlds with blocks. The Java client simulates its own movement; vanilla checks it and corrects it.

## Can start

- After track A of the overworld milestone (chunks to the client) and track A of the client events milestone (the movement event). It does not need the later worlds milestones, so it can run beside them.
- The shape data and physics (step 2) need only track 0 of the overworld milestone.

## Scope

In scope:

- Collision shapes for every block state, extracted from vanilla by `cargo xtask extract-data` (never committed).
- An engine contract `orewyn:physics/api` and its first provider `vanilla:physics`, native: collision, step-up, fluids, climbing, the block effects on movement (ice, slime, honey, soul sand, cobweb, powder snow, bubble columns), elytra and creative flight.
- Movement validation as vanilla does it (moved too quickly, moved wrongly, into a block), with a setback, behind the movement event of the client events milestone.
- Sending custom payloads to a client from a plugin, with a size limit. The client events milestone only receives them.
- Player state: sneaking, sprinting, swimming, gliding, flying, and poses. Players see each other move and join or leave each other's view.
- Game modes survival, creative, adventure and spectator; a `game-mode` world key.
- Player position, rotation and game mode saved and loaded in the vanilla player data format.

Out of scope:

- Damage from falls, drowning, lava and the void (the combat milestone).
- Breaking and placing blocks (the breaking and placing milestone).
- Vehicles (the passive mobs milestone and the pistons and minecarts milestone) and movement effects from potions (the combat milestone).
- Rules on what a move may be beyond that: they are a plugin's job.

## Design and rules

- A minimum of player tracking (players see players) is built here, shaped so that the entities milestone grows it into entity tracking. Mark it `ponytail:`.
- The movement event keeps its shape and is still raised for every move packet, so plugins also see the moves that validation refuses. Validation is the check of the Apply state ([events](../design/events.md)): a move that no plugin cancelled is checked against the live world.
- A refused move and a cancelled move take one path: the setback of [ADR 0111](../adr/0111-host-clients-and-the-setback-rule.md), to the last accepted position.
- Movement runs in the region that owns the player. A move across a region border never loses or repeats an event.
- Validation reads the blocks as they are when the move applies. A chunk that is not loaded stops nothing, and a move into it counts ([ADR 0284](../adr/0284-moves-into-unloaded-chunks-count.md); holding such moves set fast players back).
- Physics copies Java arithmetic ([data model](../design/data-model.md)); it is Tier 1.

## Shared and reused code

Reuses:

- The movement event, ping and pong of the client events milestone, `PlayerMoved` in `orewyn-model`, and the setback code in `orewyn-edge` (`states/control.rs`) and `orewyn-kernel` (`client_ops.rs`).
- The extraction pattern of `crates/orewyn/src/bin/xtask/extract_data/light.rs` with `crates/orewyn/java/LightReport.java`, for the collision shapes.
- The Java-exact maths of `orewyn-vanilla-gen` (`math`). Physics is its second user, so move the shared part to a place that both depend on.
- `WorldFolder` and the NBT code of `orewyn-anvil`, for the player data file.
- The `walker` and `spread-walker` behaviours and the swarm of `orewyn-bench`.

Builds for later:

- `vanilla:physics` as its own crate that moves any box with given dimensions, not only a player: falling blocks (the fluids and portals milestone), items (the entities milestone), mobs (the mob AI milestone), minecarts (the pistons and minecarts milestone).
- The collision shape table, also for support rules (the breaking and placing milestone), pathfinding (the mob AI milestone) and pistons (the pistons and minecarts milestone).
- A movement trace format, one `cargo xtask` command that records traces from vanilla, and their replay in `orewyn-testclient`: the entities, passive mobs and pistons and minecarts milestones add traces. Recorded traces of orewyn's own test cases are committed as test data ([ADR 0133](../adr/0133-recorded-vanilla-results-as-test-data.md)).
- A player data module in `orewyn-anvil` that keeps unknown keys: the inventories and combat milestones add fields, and the cluster services milestone moves the same data to the cluster service.

## Testing

Integration tests assert what a client observes.

- A test client walks into a wall and is set back; it walks up a slab and a stair and is not.
- Recorded vanilla movement traces (walk, jump, swim, climb, ice, slime, elytra) are accepted with no setback.
- A client that teleports 100 blocks in one packet is set back.
- A plugin sees a move that validation refuses. A move that is valid but cancelled, and one that is refused, each give one setback.
- A test client receives a custom payload from a plugin; one over the size limit fails with the reason.
- Two clients see each other move.
- Position and game mode survive a restart.

## Benchmarks

- `player-walk`: 1 to 512 walking players, with and without a subscriber to the movement event. Curves: validation linear in players; tracking no worse than near linear for spread players. Add the unit cost of one validated move to [performance](../design/performance.md).

## Docs and decisions

- `docs/design/plugins.md` (validation behind the movement event, sending custom payloads), `docs/design/edge.md`, a new movement section in `docs/design/data-model.md` or its own design file, `docs/guides/plugins.md`, `docs/glossary.md` (collision shape).
- Skills: `orewyn-game-logic` covers what validation means for the movement event, and sending custom payloads.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] A vanilla client walks and flies in an orewyn world with no false setback in the recorded traces and a manual session.
- [ ] Impossible moves are set back.
- [ ] The movement event and setback tests of the player control and client events milestones still pass with validation on.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: the physics contract, the shape data, validation behind the movement event.
2. Shapes, physics and the trace recorder.
3. Validation. Sending custom payloads.
4. Player visibility, game modes, player data. Benchmarks and docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. Player position and game mode are saved from this milestone on, because a walking player expects to return where they stood. The inventories milestone adds the inventory to the same file.
2. The ADR on unvalidated positions is replaced by a new ADR, not edited.
3. Validation runs after the plugins' decisions, so a plugin sees every move but cannot make the instance accept a refused one. A plugin that launches a player uses a teleport or abilities until velocity arrives (the entities milestone, the combat milestone).
