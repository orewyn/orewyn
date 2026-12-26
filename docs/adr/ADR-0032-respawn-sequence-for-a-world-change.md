# ADR-0032. Change worlds with the respawn sequence

## Context

A move shows the client another world without a new join, and vanilla's dimension change shows the order it expects.

## Decision

A world change sends, in this order: `respawn` with the new world, `player_position` at the arrival point, `set_default_spawn_position` and `game_event 13` (level chunks load start). The join packet is never sent again. It lists every persistent world; a temporary world is not listed.

## Consequences

`ponytail:` whether a vanilla client accepts a respawn into a world that the join packet did not list is unverified. If one refuses, list reserved names for temporary worlds in the join packet or give them names from a pool.
