# 0111. The host contract `host:clients` and the setback rule

Status: accepted

## Context

The anti-cheat plugin, which the owner put on the critical path on 2026-12-21, must kick a player, move a player back (a setback), and read and change the game mode and abilities ([milestone 0.0.10](../milestones/0.0.10.md)). A setback that the client's moves can undo is useless: moves that the client sent before it saw the teleport arrive after it. Host contract values have no records and no floats.

## Decision

- A new host contract package `host:clients@0.1.0` with two interfaces, like `host:worlds`: `read` (`game-mode`, `abilities`), which decide may call, and `manage` (`kick`, `teleport`, `set-game-mode`, `set-abilities`). Each needs the permission of the same name. The `world-plugin` world imports both.
- Changes are queued like every other host request and applied after the plugin calls of a tick, in the order asked. The kernel keeps the game mode and abilities of each player in the world directory, so reads are deterministic and replay.
- A kick ends the play state with a disconnect packet that carries the reason.
- The setback rule: a teleport sends the position packet with a new teleport ID, and the edge drops every move packet until the client confirms that ID. The kernel's position of the player is the target from the tick that applies the teleport.
- `set-game-mode` sends the game event, the tab list entry and the vanilla abilities of the mode. After a world change the edge sends the game mode again, because the respawn packet makes the client a spectator.
- `ponytail:` the position (`x y z yaw pitch`) and the abilities (`key=value` lines) cross the contract as text. Upgrade path: float and record values in `orewyn-contracts`, then records in the WIT; the SDK hides the text, so plugins do not change.

## Consequences

A plugin can act on a player's connection without new events. Every plugin in one package must ask for every permission that the package's component imports. Join and world-change teleports do not drop moves; only plugin setbacks do. The edge does not yet tell the kernel when the client toggles flying, so `abilities` reports what the host last set.
