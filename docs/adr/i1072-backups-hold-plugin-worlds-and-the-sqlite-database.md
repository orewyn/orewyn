# i1072. Backups hold the saved worlds of plugins and the SQLite database

Status: accepted

## Context

A backup held only the worlds of the config ([ADR i1052](i1052-backups-copy-the-world-folders.md)). What plugins keep, in [saved worlds](i0545-saved-worlds-record-themselves.md) and in the [database](0241-the-database-is-a-host-service.md), was lost with them ([#1072](https://github.com/orewyn/orewyn/issues/1072), part of [#286](https://github.com/orewyn/orewyn/issues/286)). A database file that is in use cannot be copied byte by byte: its newest rows are in the write-ahead log, and both change under the copy.

## Decision

- The folder `worlds.saved-folder` is copied as one path. A restore sets the whole folder aside, so a world that was created after the backup is gone from the restored instance.
- No chunk of a loaded saved world is written while the copy runs. A copy, a delete or an unload of a saved world waits for the copy.
- A `sqlite:` database, and each `<schema>.db` beside it, is copied with `VACUUM INTO`, which reads one consistent state while plugins write. A restore moves the write-ahead log of the replaced file away with it.
- MySQL and PostgreSQL databases are not backed up: their own tools are made for that.

## Consequences

The database is read after the tick that saved the worlds, so it can hold rows that are newer than the chunks. The schema of a plugin that is disabled is backed up only if the config names it. An unload, copy or delete during a copy makes the game stand still until the copy is done. `VACUUM INTO` may renumber the implicit `rowid` of a table with no integer primary key.
