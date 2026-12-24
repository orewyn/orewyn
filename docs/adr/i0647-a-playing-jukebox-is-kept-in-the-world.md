# i0647. A playing jukebox is kept in the world

Status: accepted

## Context

Hoppers must drain a jukebox as in vanilla. There the disc comes out only when its song ends,
because a playing jukebox gives a signal of 15, which holds the hoppers beside it. So a jukebox
is more than a container: the redstone engine must know whether it plays, and for how long.

## Decision

A jukebox is a container of one slot in the item transfer module
([ADR i0612](i0612-one-item-transfer-module.md)). Writing a disc into it starts the song. The
songs that play are listed in the world's live state, which the redstone engine asks through
`BlockLevel::playing`, and tick after the hoppers, as vanilla's ticker, added with the disc,
does. The block entity gets `ticks_since_song_started` once a second, so that a song goes on
after a restart. The length and the comparator output of a song are read with the items, from
the `jukebox_song` data.

## Consequences

Recorded hopper cases cover the lock and the loop. After a restart a song may repeat up to one
second. A player who puts a disc in or takes it out by hand writes the jukebox the same way
(issue 936). `/data` or a placed block with a disc does not start the song.
