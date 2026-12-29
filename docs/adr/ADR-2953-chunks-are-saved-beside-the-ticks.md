# ADR-2953. Chunks are saved beside the ticks

## Context

The tick that started a save wrote every changed chunk on the pool and waited, about 0.38 ms for each chunk when measured: 1,024 changed chunks made one tick of about 390 ms. Vanilla writes its chunks on an I/O thread.

## Decision

Where a world already does work beside its ticks, the periodic save and the save of a chunk that leaves go to one writer thread for each world. The tick shares each changed chunk and what the world holds beside it (`Saving`, [ADR-2924](ADR-2924-a-save-shares-the-chunk-and-streams-its-nbt.md)). A later tick takes the answers.

- A chunk has at most one write under way. A change meanwhile copies the chunk, and the next save takes it.
- A chunk leaves memory only after storage has confirmed it as it is. If it changed while it was written, by an entity that moved, for instance, the tick writes it and waits, so that it cannot stay for ever.
- A failed write leaves the chunk changed, and it is sent again.
- A save that is asked for (`save-all`, `save-world` of a plugin, a backup, an unload of a world, the stop) waits for every write and then writes the rest before it returns.
- A format that rewrites whole files is never written by the tick while the writer writes.

When a write is done depends on the clock, so a recording counts the batches that each tick took back, and a replay waits for that many. A recording without the count would replay with no write ever done, so the magic of the replay file is `OREWRPL4`.

## Consequences

A periodic save costs the tick about 0.3 µs for each changed chunk. A chunk is durable some ticks after the tick that saved it, and `Saved the game` of a periodic save is said before the disk has it, as in vanilla. A crash loses what was not written yet, as it lost what changed since the last save. A tick that loads a chunk waits if the writer holds the lock of its region file.
