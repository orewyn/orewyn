# i0299. Version the config schema

Status: accepted (version 2 is from [i1505](i1505-chunks-are-made-beside-the-ticks.md))

## Context

The config refuses unknown keys, so a renamed or removed key stops an instance after an update, and a file of a newer build fails on whichever key comes first. The schema freezes in the API freeze milestone.

## Decision

- The top-level key `config-version` names the schema. This build reads version 1. A file without the key is version 0.
- An older file is upgraded in memory by one step for each version, on the parsed TOML, before the keys are checked. The instance warns at start and never writes the file: it belongs to the admin, and a rewrite loses comments.
- A newer version is refused by its number, before any key is read.
- A version is raised only when a key is renamed, removed or changes its meaning or default. A new optional key needs no new version.
- The step from 0 changes nothing. Files without the key were written both before and after the defaults of `gamemode` and `regions.simulation-distance-chunks` changed, so the file cannot say which it meant, and no behaviour is changed for it.

## Consequences

A later rename is one function, and the array of steps does not compile without it. An admin edits the file to end the warning. Files of earlier schemas are kept as fixtures that must keep starting.

The [six security questions](../design/security.md#before-you-merge-a-change) for the new key: the config file is trusted, and it is read whole as before; no peer pays for it and nothing waits on it; a value that is not a version number is an error and not a panic (tested); it weakens nothing; no secret and nothing about a player reaches the new warning.
