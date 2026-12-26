# ADR-0079. `cargo xtask skills` detects skills that drift

## Context

Skills must follow the SDK. A model run is not deterministic and needs the network, so the check cannot depend on one.

## Decision

`cargo xtask skills` checks, with no network:

- the layout and the links;
- every `orewyn::` path (compiled as `use` lines), `cargo orewyn` command and flag, event and contract ID and relative link;
- every `rust` block (compiled), `rust,ignore` block (quotes a file of the example word for word) and `toml manifest` block (parsed as a manifest);
- coverage of every public SDK module, harness item, manifest key, command, template and SDK guide, with `skills/uncovered.toml` for the rest;
- the fingerprints.

A fingerprint is the [stable hash](ADR-0054-the-stable-hash.md) of each file that `sources.toml` lists. When a source changes and its hash does not, the check names the skill, the files and `cargo xtask skills --accept <name>`.

`cargo xtask check` without `--fast` also builds and tests every example and installs the skills into a new crate.

## Consequences

A fingerprint proves only that someone said they looked. Read the skill before you accept it.
