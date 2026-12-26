# ADR-0021. Create a missing config file

## Context

An admin needs a complete config file to edit.

## Decision

When the config file (the one `--config` names, or `orewyn.toml`) does not exist, orewyn creates it and any missing parent directories, with every key at its default after its doc as a comment, in the order of `KEYS`, and then reads it.

## Consequences

A typo in `--config` creates a new file instead of failing; the log line names the file.
