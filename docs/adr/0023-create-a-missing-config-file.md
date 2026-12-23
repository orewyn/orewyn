# 0023. Create a missing config file

Status: accepted

## Context

`orewyn --config <file>` failed when the file did not exist, and with no `--config` orewyn ran on built-in defaults without writing them anywhere. The owner asked for the file to be created when it is missing.

## Decision

When the config file (the one `--config` names, or `orewyn.toml`) does not exist, orewyn writes it with every key at its default, each after its doc as a comment, in the order of `KEYS`, and then reads it as usual. Missing parent directories are created too.

## Consequences

- A first run leaves a complete, commented file to edit.
- A typo in `--config` creates a new file instead of failing; the log line names the file it created.
