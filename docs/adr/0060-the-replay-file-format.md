# 0060. The replay file format

Status: accepted (the magic is `OREWRPL2` since [i1505](i1505-chunks-are-made-beside-the-ticks.md))

## Context

A recording must be written without ever slowing a tick, and read back by a tool that refuses what it does not understand. [ADR 0022](0022-capture-vanilla-server-traffic.md) did the same for captures.

## Decision

- Magic `OREWRPL1`, then records: a little-endian `u32` length and that many bytes of JSON. Each record is written with one `write`, so a sink that is read while it is written holds whole records. JSON keeps a file readable with any tool and lets the model types carry their `serde` derives; the cost is size, which `[replay] full-outputs = false` keeps small.
- The header record holds the orewyn version, the protocol version, the tick length, one digest for each part of the config that decides outputs (`max-players`, `worlds`, `plugins` without the directory, `plugin-limits` without the hard deadline, which is wall-clock time, `events`) so that a refusal can name the part, the digest of each plugin package by file name, and whether the records keep outputs.
- Then one record for each tick: the tick number, the inputs in the order the kernel drained them (presence, logins, status), the digest of the outputs (the stable hash of the output lines of the tick) and, with `full-outputs`, the output lines as text.
- The recorder is a bounded in-memory buffer of 8,192 ticks drained by a writer thread. A full buffer ends the recording with one log line, never a tick.
- Recording is off by default: `[replay] record = true` or `--record <file>`. Tests record in memory with `Instance::start_recorded`.
- The reader returns an error for a truncated or unknown file and never panics (a fuzz target checks it).

## Consequences

The format is versioned by its magic. A new record kind needs a new magic until the reader skips unknown records.
