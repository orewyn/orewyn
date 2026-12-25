# i0428. Log files that rotate

Status: accepted; the text format of the lines is replaced by logfmt ([ADR i1457](i1457-opentelemetry-for-logs-metrics-and-traces.md))

## Context

The binary wrote only to standard output and only `RUST_LOG` set the level. An admin needs a log that is kept, that cannot fill the disk, and that can quiet one plugin.

## Decision

- `[log]` holds `level`, `dir` (default `logs`), `max-size-kib`, `max-files` and `player-addresses`; `log-level` in a plugin's table sets that plugin's own lines and those of the IDs under it.
- The files are `latest.log` and `YYYY-MM-DD-N.log`, rotated by size and by UTC day, the oldest deleted over `max-files`. A restart appends.
- Rotation is our own module in `orewyn::instance::logging`: `tracing-appender` rotates by time only, and neither caps the size nor names files this way.
- Plugin lines have the target `orewyn::plugin`, written in one place (`orewyn::plugin::logs`). One filter reads their `plugin` field, so every output agrees. `RUST_LOG` is read as a `target=level` list (`Targets`), no longer with span filters, which orewyn does not use.
- Every output goes through the redaction of [ADR 0251](0251-one-redaction-module.md). `player-addresses = true` keeps addresses in the log, never in crash reports, and is logged as a warning.
- Rotated files are not compressed. A file that cannot be written never stops the instance.

## Consequences

A default instance now creates `logs/`. Lines are written on the thread that logs them, so a stalled disk stalls it; a writer thread behind a bounded queue is the upgrade path. Two instances must not share a directory.
