# ADR-3470. A released program extracts its own vanilla data

## Context

A release holds no Mojang data ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)), and an `xtask` finds its files in the checkout that it was compiled in.

## Decision

- The extraction is the crate `orewyn-extract`. `orewyn extract-data` and `cargo xtask extract-data` both run it.
- The crate compiles in the Java programs and the list of synchronized registries that it needs, and reads the server jar itself. It needs no checkout and no tool of the JDK but `java`.
- `orewyn extract-data` takes the release that the program is made for, and writes into `data-dir`.
- It downloads nothing before the Minecraft EULA is accepted: with `--accept-eula`, with `eula=true` in `./eula.txt`, or with a yes at a terminal.
- An instance never extracts by itself.

## Consequences

The admin needs a JDK and network access once for each release that changes the data. The released program carries an HTTPS client that only this command uses.
