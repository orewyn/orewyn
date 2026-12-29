# ADR-3187. Plugins may replace the version command

## Context

`version` changes no game, so it was built in with vanilla's lines and reserved. The owner wants commands free for plugins, and a default that names what the instance runs.

## Decision

- `version` is not reserved: a plugin's `version` replaces the built-in one, as [ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md) says of the commands that change a game.
- Every player may run the built-in one.
- `vanilla:commands` does not turn the built-in one off.
- The built-in one shows the Minecraft version, the Orewyn version and the commit, not vanilla's lines.
- A build script of the crate `orewyn` reads the commit from `git`, or from `OREWYN_COMMIT` when it is set.

## Consequences

A build from a source archive without `OREWYN_COMMIT` shows `unknown`. The commit does not say whether the checkout had changes of its own.
