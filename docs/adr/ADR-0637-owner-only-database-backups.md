# ADR-0637. Database backups and restores are for the instance user only

## Context

A backup of `service.db` or of a plugin database was made with `VACUUM INTO` and followed the umask. `orewyn restore` copied that file, mode included, into place. Other users of the machine could read player data from it. [ADR-0628](ADR-0628-owner-only-cluster-databases.md) covers only a database that orewyn creates.

## Decision

- On Unix, a backup creates the file of a database with mode 0600 before `VACUUM INTO` fills it.
- On Unix, a restore creates the database with mode 0600 and copies the content into it. It does not take the mode of the backup copy, so a backup from an earlier version is restored owner-only too.
- Backup folders, world files and the databases that a restore sets aside keep their modes.

## Consequences

A tool that runs as another user needs a changed mode to read a backup, and again after a restore. A backup that an earlier version made stays readable until the admin changes its mode. Windows is not covered.
