# ADR-0530. Size limits for files that are read whole

## Context

Worlds that others made can hold files of several GiB, which would take that memory at load.

## Decision

- Every file of a world that is read whole goes through one reader that takes a limit. It checks the length before it reads and stops at the limit while it reads.
- The limits are 64 MiB for a gzip NBT file, 16 MiB for a JSON or TOML file and 1 GiB for a Slime or Polar world. A Slime or Polar save over 1 GiB fails.
- There is no config key.

## Consequences

A file over its limit gives the same error as one that cannot be read. Statistics over the limit are logged and read as empty.
