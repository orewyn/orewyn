# ADR-2816. A plugin's settings file can be YAML, read by saphyr-parser

## Context

Bukkit and Paper plugins use `config.yml`, so admins who come from there write YAML. YAML can expand without end through aliases, and YAML 1.1, which Bukkit reads, and YAML 1.2 give some plain words different meanings.

## Decision

The settings file may also be `config.yml` or `config.yaml`, and `config_tree` reads any `.yml` or `.yaml` file of the folder as YAML. A folder has at most one settings file, as in [ADR-2814](ADR-2814-plugin-settings-can-be-json.md).

`saphyr-parser` gives the events with their places, and `orewyn-config` builds the tree from them. It is pure Rust, has no `unsafe` code of its own, passes the YAML test suite and lets the block depth be limited. A `serde` crate would hide the aliases, tags and duplicate keys that the reader has to refuse with their line, and a reader of our own for a part of YAML is one more parser to keep safe.

The reader takes YAML 1.2 with the core schema and stops at the first error, because the parser can give one without end. It refuses, with line and column and no text of the file ([ADR-0626](ADR-0626-a-parse-error-never-quotes-the-line.md)): anchors, aliases, tags, a plain `<<` key, a second document, a key that is there twice, is empty or is a list or a table, a top level that is not a table, a whole number that does not fit 64 bits, and more than 100 lists and tables inside one another, block and flow together. It also refuses a plain `yes`, `no`, `on` or `off` as a value and a plain whole number with a leading zero, which YAML 1.1 reads differently. `null`, `~` and no value are not set.

Keys are added to TOML files only, as for JSON.

## Consequences

Some files that Bukkit takes are refused until the admin changes them. The limits can be widened later without changing what a file that is taken means.
