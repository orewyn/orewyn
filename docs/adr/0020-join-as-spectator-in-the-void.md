# 0020. Join as a spectator in the void

Status: accepted; the `incomplete` flag is superseded by [0021](0021-play-wire-shapes.md)

## Context

The protocol and status milestone asks for a client to join an empty void world and stay connected. The 26.4.1 client shows the "loading terrain" screen until its level-load tracker says the level is ready. The tracker is ready when the chunk under the camera has arrived, when the camera is outside the build height, or when the player is a spectator. Otherwise it waits 30 seconds and gives up. orewyn sends no chunks in that milestone.

The play state has about 210 packets. The join needs 10 of them. Writing the rest is step 7 of the milestone.

## Decision

- The player joins `minecraft:overworld` as a spectator at (0.5, 64, 0.5), after `game_event` 13 (level chunks load start). The client leaves the loading screen at once, with no chunks.
- Before `game_event` 13, the player gets its own tab-list entry (`player_info_update`: add player, game mode spectator, listed). The client reads its own game mode from that entry, not from the join packet; without it the client is no spectator and shows "loading terrain" for 30 seconds.
- The view distance and simulation distance are 2.
- A state file can say `incomplete = true`. The generator then reports, and does not reject, the packets the file leaves out. `play.toml` is incomplete until step 7. Until then the edge and the test client skip play packets they cannot decode.

## Consequences

- No chunk or light code is needed for this milestone. A survival or creative player needs empty chunks, which is later work.
- Skipping unknown play packets is lenient. When the play schema is complete, `incomplete` goes away and an unknown packet is an error again (ponytail comments mark both places).
