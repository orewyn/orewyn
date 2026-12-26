# i1420. Size limits for files that are read whole

Status: accepted

## Context

Level data, player data, advancements, statistics and Slime and Polar worlds were read whole with no limit. The admin installs worlds that others made, so one file of several GiB takes that memory at load.

## Decision

Every file of a world that is read whole goes through one reader that takes a limit. It checks the length before it reads and stops at the limit while it reads. The limits are 64 MiB for a gzip NBT file, 16 MiB for a JSON or TOML file and 1 GiB for a Slime or Polar world. A Slime or Polar save over 1 GiB fails, so that orewyn never writes a world that it cannot open.

There is no config key: no real world file comes near a limit.

## Consequences

A file over its limit gives the same error as one that cannot be read. Statistics over the limit are logged and read as empty, as vanilla does with a bad file. A new reader of a world file uses the same function.
