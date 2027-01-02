# ADR-3752. A restore can name single worlds

## Context

A restore put back every copy of a backup ([ADR-0452](ADR-0452-backups-copy-the-world-folders.md)). One broken world cost every other world what happened since the backup.

## Decision

- `orewyn restore <name>` takes `--world <id>`, more than once, `--saved-worlds` and `--database`. With any of them only what they name is restored. The two extra flags are no world IDs, so no world can be named like them.
- A copy is the smallest thing that a restore puts back. Worlds that share a folder, and saved worlds inside it, come back with it, and the command names them first.
- Every part is checked before any is changed. A part that the backup does not hold is refused, and so is a folder that holds a world which its copy lacks: the restore would take that world away.

## Consequences

- The player data comes back with the default world.
- After the config moved worlds into one folder, only a restore of the whole backup writes it.
