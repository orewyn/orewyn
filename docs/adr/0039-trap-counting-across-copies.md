# 0039. Traps count across the copies of one plugin

Status: accepted

## Context

A world-scope plugin has a copy in each world. Open question 2 of the world plugins prompt: count the traps of all copies together and disable the plugin everywhere, or disable only the world whose copy keeps trapping.

## Decision

- A trap ends that copy only. The host starts a new copy in the same world at once, and the new copy gets `init` and `start` again. The copies in other worlds continue.
- `traps-before-disable` counts the traps of all copies of one plugin together. At the limit the host disables the plugin in every world, and its hard dependents. The alert line names the plugin and the count.
- `ponytail:` per-world disable stays an open question. Upgrade path: count traps for each plugin and world, and disable that world's copy; the config key can stay.

## Consequences

One broken match can disable a minigame plugin in all worlds. That is the safe default for the world plugins milestone; the other choice needs a policy for the world that stays without its copy.
