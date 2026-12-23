# 0099. Installing skills with `cargo orewyn new`

Status: accepted

## Context

Most plugins live in their own repositories. A skill that exists only in orewyn's repository helps nobody there.

## Decision

- `cargo orewyn new` copies `SKILL.md` and `reference/` of every skill except `orewyn-skills-maintain` into `skills/<name>/` of the new crate, and makes the two symlink folders. `--no-skills` leaves them out. The examples and `sources.toml` stay in orewyn: they are checks of orewyn's own.
- `skills/.orewyn-rev` holds the orewyn revision of the copy. Relative links to orewyn's docs are rewritten to `https://github.com/orewyn/orewyn/blob/<rev>/docs/...`.
- `cargo orewyn skills` replaces only the folders it installs and prints which changed; a skill the developer added is not touched. `cargo orewyn build` warns, and does not fail, when `.orewyn-rev` differs from the SDK's revision.
- The revision is the commit of a git dependency, or the HEAD of the checkout for a path dependency. The skills come from the SDK's checkout; there is no network access beyond what cargo does.
- ponytail: the skills ship in the source of the SDK checkout. Upgrade path: after the 0.7.3 freeze they ship in the published crate.

## Consequences

A plugin author gets skills that match the SDK they build against. A checkout that is not a git repository pins to `main`.
