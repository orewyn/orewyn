# ADR-0308. Version the config schema

## Context

The config refuses unknown keys, so a renamed or removed key stops an instance after an update, and a file of a newer build fails on whichever key comes first.

## Decision

- The top-level key `config-version` names the schema. A file without the key is version 0.
- An older file is upgraded in memory by one step for each version, on the parsed TOML, before the keys are checked. The instance warns at start and never writes the file: it belongs to the admin, and a rewrite loses comments.
- A newer version is refused by its number, before any key is read. A value that is not a version number is an error.
- A version is raised only when a key is renamed, removed or changes its meaning or default. A new optional key needs no new version.
- The step from 0 changes nothing: a file without the key cannot say which defaults it meant.

## Consequences

An admin edits the file to end the warning. A later rename is one function.
