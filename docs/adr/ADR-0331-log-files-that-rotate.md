# ADR-0331. Log files rotate by size and day

## Context

An admin needs a log that is kept, that cannot fill the disk, and that can quiet one plugin.

## Decision

- `[log]` holds `level`, `dir` (default `logs`), `max-size-kib`, `max-files` and `player-addresses`. `log-level` in a plugin's table sets that plugin's own lines and those of the IDs under it.
- The files are `latest.log` and `YYYY-MM-DD-N.log`, rotated by size and by UTC day; the oldest over `max-files` is deleted. A restart appends.
- Rotation is our own module in `orewyn::instance::logging`, because `tracing-appender` neither caps the size nor names files this way.
- Plugin lines have the target `orewyn::plugin`, written in one place (`orewyn::plugin::logs`). One filter reads their `plugin.id` field, so every output agrees. `RUST_LOG` is read as a `target=level` list, without span filters.
- Every output goes through the redaction of [ADR-0178](ADR-0178-one-redaction-module.md). `player-addresses = true` keeps addresses in the log, never in crash reports, and is logged as a warning.
- Rotated files are not compressed. A file that cannot be written never stops the instance.

## Consequences

`ponytail:` lines are written on the thread that logs them, so a stalled disk stalls it; a writer thread behind a bounded queue is the upgrade path. Two instances must not share a log directory.
