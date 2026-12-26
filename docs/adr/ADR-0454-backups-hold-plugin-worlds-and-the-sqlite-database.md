# ADR-0454. Backups hold the saved worlds of plugins and the SQLite database

## Context

Plugins keep data in saved worlds ([ADR-0384](ADR-0384-saved-worlds-record-themselves.md)) and in the database ([ADR-0171](ADR-0171-the-database-is-a-host-service.md)). A database in use cannot be copied byte by byte.

## Decision

- The folder `worlds.saved-folder` is copied as one path. A restore sets the whole folder aside, so a world created after the backup is gone from the restored instance.
- No chunk of a loaded saved world is written while the copy runs. A copy, delete or unload of a saved world waits for the copy.
- A `sqlite:` database, and each `<schema>.db` beside it, is copied with `VACUUM INTO`, which reads one consistent state while plugins write. A restore moves the write-ahead log of the replaced file away with it.
- MySQL and PostgreSQL databases are not backed up: their own tools are made for that.

## Consequences

- The database is read after the tick that saved the worlds, so it can hold rows newer than the chunks.
- The schema of a disabled plugin is backed up only if the config names it.
- An unload, copy or delete during a backup stalls the game until the backup's copy is done.
- `VACUUM INTO` may renumber the implicit `rowid` of a table with no integer primary key.
