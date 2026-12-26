# ADR-0401. A playing jukebox is kept in the world

## Context

A playing jukebox gives a signal of 15, which holds the hoppers beside it until the song ends. The redstone engine must know whether it plays, and for how long.

## Decision

- A jukebox is a container of one slot in the item transfer module ([ADR-0393](ADR-0393-one-item-transfer-module.md)). Writing a disc into it starts the song.
- The songs that play are listed in the world's live state, which the redstone engine asks through `BlockLevel::playing`. They tick after the hoppers, as in vanilla.
- The block entity gets `ticks_since_song_started` once a second, so that a song goes on after a restart.
- The length and comparator output of a song are read with the items, from the `jukebox_song` data.

## Consequences

- After a restart a song may repeat up to one second.
- `/data` or a placed block with a disc does not start the song.
