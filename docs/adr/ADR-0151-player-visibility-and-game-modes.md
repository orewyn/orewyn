# ADR-0151. Players see players, and worlds set a game mode

## Context

Players of one world see each other, and worlds need their own game modes.

## Decision

- A world table has a `game-mode` key: `survival`, `creative`, `adventure` or `spectator`. A player who joins for the first time or enters the world gets the mode. An empty value keeps the player's mode, and a new player gets `gamemode` ([ADR-0422](ADR-0422-settings-of-the-worlds.md)).
- The kernel owns visibility. It tells each client what changed in the tab list and in its view as neutral values, once a tick, through the entity tracker ([ADR-0239](ADR-0239-tracking-in-the-tick.md)). The edge turns them into packets and fills in the profile and entity ID.
- A player sees players of the same world within the view distance, measured horizontally. Spectators are hidden from everyone but spectators. The tab list holds every player of the instance unless a plugin changes it.
- Poses come from what the client says (sneak key, sprint commands, elytra start); a glide ends on landing. Swimming is sprinting in water.

## Consequences

Players who stand together cost packets in the square of their number, as in vanilla. The hat and jacket layers follow the skin settings that the client sent when it joined, not later changes.
