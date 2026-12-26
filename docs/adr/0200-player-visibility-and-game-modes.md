# 0200. Players see players, and worlds set a game mode

Status: accepted; [ADR 0665](0665-tracking-in-the-tick.md) replaces its own visibility loop with the entity tracker. [ADR i0794](i0794-settings-of-the-worlds.md) changes the mode of a new player in a world with no `game-mode`.

## Context

The [movement milestone](../milestones/movement.md) asks for players who see each other and for a game mode for each world. Entity tracking belongs to the entities milestone, so what the movement milestone builds must be small and easy to replace.

## Decision

- A world table has a `game-mode` key: `survival`, `creative`, `adventure` or `spectator`. A player who joins or enters that world gets the mode. An empty value keeps the mode that the player has; a player joins such a world as a spectator, as before ([ADR 0020](0020-join-as-spectator-in-the-void.md)). The default world of an empty config is `survival`; a world table that the admin writes is empty by default, so void worlds stay as they were.
- The kernel owns visibility. Once a tick, after the changes of the tick, it tells each client what changed in the tab list and in its view, as neutral `Tracked` values. The edge turns them into packets and fills in the profile and entity ID from a roster of the players in play.
- A player sees players of the same world within the view distance, measured horizontally. Vanilla hides spectators from everyone but spectators, and so does orewyn. The tab list holds every player of the instance.
- Poses come from what the client says (sneak key, sprint commands, elytra start); a glide ends on landing. Swimming is sprinting in water.
- `ponytail:` players only, with one full position for each move and all of it sent from the tick thread. A grid of the view range keeps the cost near linear for spread players. Upgrade path: entity tracking of the entities milestone.

## Consequences

Players who stand together cost packets in the square of their number, as in vanilla: the gate expects a quadratic `packets-out` for `core:region-map-clustered`. Plugins do not choose who sees whom yet. The hat and jacket layers follow the skin settings that the client sent when it joined, not later changes.
