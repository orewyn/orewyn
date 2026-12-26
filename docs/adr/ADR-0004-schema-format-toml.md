# ADR-0004. Write the schema in TOML

## Context

The schema must be readable and produce small, clear diffs.

## Decision

The schema is TOML. Field types are short strings in a small type grammar, such as `varint`, `string(16)` or `option(uuid)`. The reasons are in `schema/README.md`.

## Consequences

The generator parses it with the `toml` crate, which the config file needs anyway.
