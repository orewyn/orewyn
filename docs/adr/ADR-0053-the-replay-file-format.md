# ADR-0053. The replay file is length-prefixed JSON records

## Context

A recording must be written without ever slowing a tick, and read by a tool that refuses what it does not understand.

## Decision

- Magic `OREWRPL2`, then records: a little-endian `u32` length and that many bytes of JSON. Each record is written with one `write`, so a sink read while it is written holds whole records.
- The header holds the orewyn and protocol versions, the tick length, a digest for each part of the config that decides outputs (so a refusal can name the part; wall-clock limits such as the hard deadline are left out), the digest of each plugin package by file name, and whether records keep outputs.
- Then one record per tick: the tick number, the inputs in the order the kernel took them, the digest of the output lines and, with `replay.full-outputs`, the lines as text.
- The recorder is a buffer of 8,192 ticks drained by a writer thread. A full buffer ends the recording with one log line, never a tick.
- Recording is off by default: `[replay] record = true` or `--record <file>`.
- The reader returns an error for a truncated or unknown file and never panics; a fuzz target checks it.

## Consequences

The magic versions the format. A new record kind needs a new magic while the reader does not skip unknown records.
