# Milestone: client events

This is the prompt for the client events milestone. A sheepdog watches every step the flock takes: this milestone lets a plugin see each thing a client does, as it does it. The owner asked for these SDK needs on the critical path on 2026-12-21, so the parts of the blocks and players milestones and later that need no world physics, items or entities move here.

Status: planned on 2026-12-21. Runs beside the worlds milestones. Built in three parallel tracks. Done so far: track A ([ADR-0103](../adr/ADR-0103-client-events.md)) and track C: menus ([ADR-0099](../adr/ADR-0099-plugin-menus.md)), operator levels ([ADR-0100](../adr/ADR-0100-operator-levels.md)) and the harness gaps.

---

You are a senior Rust engineer. You build the client events milestone of orewyn, on top of the plugin display milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the player control and plugin display milestone prompts first. The rules, checks and principles of earlier milestones still apply.

## Tracks

| Track | Builds | Moved from |
|---|---|---|
| A | A cancellable movement event for each move packet: position, rotation, on-ground, horizontal collision. A cancelled move sets the player back. A ping primitive, with the answer (pong) as an event ordered with the movement events | movement |
| B | Events for arm swing, dig, use item on a block (place), use item and held slot change. Custom payloads in play as an event | movement, breaking and placing |
| C | Menus: a plugin opens a generic container with named items for a player, hears clicks and closing, and closes it. A query for a player's operator level from `ops.json`. Test harness gaps (pull request 4): plugin settings, client brand and channels, confirming setbacks | inventories, chat and commands |

## Rules

- Only `orewyn-edge` knows packets; plugins see neutral events ([ADR-0005](../adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
- An instance with no subscriber to an event pays no plugin call for it.
- The order of one client's events is the order of its packets.
- Events tell what the client did. Cancelling a dig or a place changes no block, because clients cannot break or place blocks yet (the breaking and placing milestone); the event is there so a plugin can check and act. Block writes by plugins belong to the temporary worlds milestone.
- A menu is not an inventory: a click never moves an item. The plugin decides what a click does.

Out of scope: movement prediction, collisions, effects, attack and interact entity events (the combat milestone, players are not yet entities to each other), holograms (the entities milestone), bounded block writes (the temporary worlds and breaking and placing milestones).

## Testing

Integration tests assert what a test client observes, at instance, world and region scope.

## Docs and decisions

`docs/design/plugins.md`, `docs/design/events.md`, `docs/guides/plugins.md`, `docs/reference/`, the skills (`orewyn-game-logic`, `orewyn-testing`), one ADR per contract.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Each event and call works at instance, world and region scope.
- [ ] Docs, skills and ADRs are updated as listed.
