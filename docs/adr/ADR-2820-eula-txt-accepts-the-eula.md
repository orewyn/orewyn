# ADR-2820. `eula.txt` of the working folder accepts the Minecraft EULA

## Context

The `cargo xtask` tasks that run Mojang's programs ask for `--accept-eula`. An admin who runs a vanilla server has already accepted the EULA in its `eula.txt`.

## Decision

Where Orewyn asks for the EULA, `eula=true` in the `eula.txt` of the working folder counts as the answer, and `--accept-eula` stays. `orewyn import` copies the file next to the config as it is. Orewyn never writes `eula=true` for the person: the only file it writes is the one of the throwaway vanilla server that a task starts after the person has accepted.

## Consequences

A file that is missing, says `false` or cannot be read accepts nothing. The file counts in the folder that a task is run from, not in the root of the workspace. An instance that needs nothing from Mojang starts without it. Whether a download by the instance needs it is decided with #1855.
