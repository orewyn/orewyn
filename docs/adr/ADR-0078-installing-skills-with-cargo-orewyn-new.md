# ADR-0078. `cargo orewyn new` installs the skills into the plugin crate

## Context

Most plugins live in their own repositories, where a skill kept only in orewyn helps nobody.

## Decision

- `cargo orewyn new` copies `SKILL.md` and `reference/` of every skill except `orewyn-skills-maintain` into `skills/<name>/` of the new crate, and makes the two symlink folders. `--no-skills` leaves them out. The examples and `sources.toml` stay in orewyn.
- `skills/.orewyn-rev` holds the orewyn revision of the copy: the commit of a git dependency, or the HEAD of the checkout for a path dependency. Relative links to orewyn's docs are rewritten to `https://github.com/orewyn/orewyn/blob/<rev>/docs/...`.
- `cargo orewyn skills` replaces only the folders it installs and prints which changed. It does not touch a skill that the developer added.
- `cargo orewyn build` warns, and does not fail, when `.orewyn-rev` differs from the SDK's revision.
- The skills come from the SDK's checkout. There is no network access beyond what cargo does.

## Consequences

A checkout that is not a git repository pins to `main`.
