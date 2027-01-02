# ADR-3747. A management client follows the log through a bounded queue of its own

## Context

A panel must show the log of an instance as it is written, without access to its files. A panel that reads slowly must not hold up a tick or the other outputs of the log.

## Decision

- **Methods.** `orewyn:log/subscribe` takes a lowest level and, optionally, one plugin, which covers the IDs below it; `orewyn:log/unsubscribe` ends it. Each line is an `orewyn:notification/log/line`. Both methods answer before the instance has started, so a panel sees the start.
- **The same lines.** A follower gets the lines that the log takes under `log.level`, `log-level` and `RUST_LOG`, redacted by the module of [ADR-0178](ADR-0178-one-redaction-module.md), with `log.player-addresses` as for the files. A message or attribute is cut at 4096 bytes.
- **Never in the way.** The thread that logs only puts the line into a queue of 256 for each follower, or counts it as missed; the client's task cleans and sends it. `orewyn:notification/log/dropped` gives the count.
- **No feeding itself.** The reads and writes of a management socket, whose libraries log at `trace`, never reach a follower.
- **Binary only.** The lines come from the log that the binary starts. In a process that started its own log, `subscribe` answers `false`.

## Consequences

A follower cannot see what the libraries log about management sockets; the log files still hold it. Lines from before a subscription are not sent.
