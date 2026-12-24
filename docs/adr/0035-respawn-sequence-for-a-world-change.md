# 0035. The respawn sequence for a world change

Status: accepted

## Context

A move shows the client another world. The prompt asks to verify the sequence against a capture of a vanilla dimension change before building it.

`cargo xtask capture --accept-eula --dimension-change` runs the vanilla server, connects the test client, and moves the player with the console command `execute in minecraft:the_end run tp Capture 0 100 0` half way through. `cargo run -p orewyn --features testclient --example dump_capture -- <file>` prints the clientbound play packets. The capture of 26.4.1 holds, after the move: `respawn` (dimension `minecraft:the_end`), `change_difficulty`, `entity_event`, `commands`, `player_position`, `set_chunk_cache_center`, `system_chat`, `player_abilities`, `initialize_border`, `set_time`, `set_default_spawn_position`, `game_event 13`, then the chunks. The join packet had listed the End.

## Decision

A move sends, in this order: `respawn` with the new dimension name, the overworld dimension type and the spectator game mode; `player_position` at the new spawn point; `set_default_spawn_position`; `game_event 13` (level chunks load start). The packets that vanilla sends for terrain, the border, the time and the abilities are not needed in a void world.

The join packet lists every persistent world in its dimension names. A temporary world is not listed. `ponytail:` no vanilla client was available in this environment, so it is not verified that a client accepts a respawn into a dimension name that the join packet did not list (the vanilla server lists every dimension of the server in its join packet, so the capture cannot answer it). If a client refuses, the options are to list a fixed set of reserved names for temporary worlds in the join packet, or to give temporary worlds a persistent name from a pool. The prompt forbids sending the join packet again.

## Consequences

The edge needs the world ID, the spawn point and the dimension type only. The kernel tells it through a bounded channel of neutral commands (`PlayerCommand::Respawn`), and the edge knows nothing of plugins.
