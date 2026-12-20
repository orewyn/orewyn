# 0060. The replay file format

Status: accepted

## Context

A recording must be written without ever slowing a tick, and read back by a tool that refuses what it does not understand. [ADR 0022](0022-capture-vanilla-server-traffic.md) did the same for captures.

## Decision

- Magic `LOAMRPL1`, then length-prefixed records, all integers little-endian.
- The header record holds the Loam version, the protocol version, the digest of the config and the digest of each plugin package.
- Then one record for each tick: the tick number, the inputs, the digest of the outputs and, with `--full`, the outputs as text.
- The recorder is a bounded in-memory buffer drained by a writer thread. A full buffer drops the recording with one log line, never a tick.
- Recording is off by default: `[replay] record = true` or `--record <file>`.
- The reader returns an error for a truncated or unknown file and never panics (a fuzz target checks it).

## Consequences

The format is versioned by its magic. A new record kind needs a new magic until the reader skips unknown records.
