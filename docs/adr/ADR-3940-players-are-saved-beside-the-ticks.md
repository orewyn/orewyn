# ADR-3940. Players are loaded and saved beside the ticks

## Context

The tick read, merged and wrote the three files of each player, about 1 ms for one player when measured, and four syncs. The periodic save did this for every player in one tick.

## Decision

The player files and the advancement files each have one thread that reads and writes them in the order asked, as chunks have ([ADR-2953](ADR-2953-chunks-are-saved-beside-the-ticks.md)). The tick hands it a copy.

- A queue holds at most one entry for each player and kind of work. A newer save replaces one that still waits.
- A read is answered from the copy while its write is not done, so a player who joins again never gets older data.
- An accepted login asks for the read, so that the join finds it done. A join that comes first waits for it.
- A failed write is logged, counted, warns the operators and is kept. The next periodic or full save tries it again.
- A stop, a full save and a backup wait until every write is done or has failed.
- The periodic save copies at most 4 players in each tick. A full save copies all at once.
- A file that already holds what would be written is not written.
- A cluster instance keeps players in memory for the service, as before.

A recording holds what each join loaded, and nothing in the simulation depends on when a write ends, so the replay format does not change.

## Consequences

A save is on disk some time after the tick that asked for it, and a crash loses what was not written yet, as for chunks. The periodic save of 100 players takes 25 ticks. NBT calls on a player and plugin values that are read for a player with nothing waiting still read the file on the tick.
