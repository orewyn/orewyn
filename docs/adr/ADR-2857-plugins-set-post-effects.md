# ADR-2857. Plugins set the post effects of a player

## Context

`/posteffect` adds, removes, lists and clears the shaders on a player's screen, and vanilla saves them with the player. The SDK had no call for them ([#2857](https://github.com/orewyn/orewyn/issues/2857)).

## Decision

- `host:players/state.post-effects` gives the list. `host:players/change` has `add-post-effect`, `remove-post-effect` and `clear-post-effects`.
- The list is in the player's row and is saved as vanilla's `post_effects`. The command itself is a plugin's.
- The client is told the whole list after each change, and whenever it starts over: join, respawn and world change.
- A player holds at most 1024 effects.

## Consequences

Vanilla tells a client at most once a tick; several changes in one tick send several lists here, and the last one stands. Vanilla has no limit on the list.
