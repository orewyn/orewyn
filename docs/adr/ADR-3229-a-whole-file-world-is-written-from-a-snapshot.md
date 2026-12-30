# ADR-3229. A whole-file world is written from a snapshot, once for each save interval

## Context

A format that keeps a world in one file encodes every chunk to save one. Its storage held a copy of each loaded chunk, and encoded the file under the lock that a load takes, so a tick could wait for the whole write ([ADR-2953](ADR-2953-chunks-are-saved-beside-the-ticks.md)).

## Decision

The storage and the running world share each chunk (`load_shared`, `keep`). A tick hands the changed chunks to the storage, which only keeps them in memory, so they count as saved and may leave memory. `commit` writes the file from a snapshot of the shared chunks, without the lock that a load or `keep` takes. The chunk writer commits once for each save interval. A save that is asked for, and the stop, commit before they return.

A save of a chunk that leaves does not commit. A commit that fails keeps the world unsaved and the next one tries again.

## Consequences

A crash loses what was kept since the last commit, also of chunks that left memory, and the file on disk stays whole. With a save interval of 0 or autosave off, the file is written only by a save that is asked for and at the stop. A chunk that the world changes, or saves with what only the world holds, is copied, and is in memory twice until it leaves.
