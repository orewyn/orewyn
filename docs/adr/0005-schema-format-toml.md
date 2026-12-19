# 0005. Write the schema in TOML

Status: accepted

## Context

The schema must be readable and produce small, clear diffs. Options were TOML, KDL, JSON and YAML.

## Decision

Use TOML. Field types are short strings in a small type grammar, such as `varint`, `string(16)` or `option(uuid)`. The reasons are in `schema/README.md`.

## Consequences

The generator parses TOML with the `toml` crate, which the config file needs anyway. No new parser dependency.
