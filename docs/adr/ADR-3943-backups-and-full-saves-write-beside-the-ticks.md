# ADR-3943. Backups and full saves write beside the ticks

## Context

The tick that started a backup or a full save wrote every changed chunk and waited, about 0.59 ms of CPU for each chunk, and a full save during a backup held the tick until the whole copy was done. This replaces the "one save on the tick" of [ADR-0452](ADR-0452-backups-copy-the-world-folders.md) and [ADR-0316](ADR-0316-save-stop-message-and-follow-over-management.md).

## Decision

- A backup and a full save (`save-all`, `server/save`, a plugin's `save-all`) hand every changed chunk, as it is in that tick, to the [chunk writers](ADR-2953-chunks-are-saved-beside-the-ticks.md), also one that a writer already holds an older version of. A later tick asks whether the writers have written them, and only then answers.
- A backup pins the other files and reads the databases in the tick that it starts in, holds all later chunk writes, and copies the folders once the writers are done. So it holds that tick.
- A full save that is asked for while a backup runs waits for the end of the backup, and the ticks go on.
- The players and the small files are still written in the tick that starts the save.
- A stop, an unload, a plugin's save of one world, and `save-all` inside a function still wait on the tick.
- RCON and the management protocol put no time limit on a save.

## Consequences

The tick still copies each changed player, lights what waits for light and links the other files. A database in a backup can be a little older than before. A failed write is reported when the writers are done, not in the tick that asked. A line that a plugin runs gets only the first line of a `save-all`.
