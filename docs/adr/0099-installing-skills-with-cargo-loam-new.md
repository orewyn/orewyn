# 0099. Installing skills with `cargo loam new`

Status: accepted

## Context

Most plugins live in their own repositories. A skill that exists only in Loam's repository helps nobody there.

## Decision

- `cargo loam new` copies `SKILL.md` and `reference/` of every skill except `loam-skills-maintain` into `skills/<name>/` of the new crate, and makes the two symlink folders. `--no-skills` leaves them out. The examples and `sources.toml` stay in Loam: they are checks of Loam's own.
- `skills/.loam-rev` holds the Loam revision of the copy. Relative links to Loam's docs are rewritten to `https://github.com/ImTomEddy/loam/blob/<rev>/docs/...`.
- `cargo loam skills` replaces only the folders it installs and prints which changed; a skill the developer added is not touched. `cargo loam build` warns, and does not fail, when `.loam-rev` differs from the SDK's revision.
- The revision is the commit of a git dependency, or the HEAD of the checkout for a path dependency. The skills come from the SDK's checkout; there is no network access beyond what cargo does.
- ponytail: the skills ship in the source of the SDK checkout. Upgrade path: after the 0.7.3 freeze they ship in the published crate.

## Consequences

A plugin author gets skills that match the SDK they build against. A checkout that is not a git repository pins to `main`.
