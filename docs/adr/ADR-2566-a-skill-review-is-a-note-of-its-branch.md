# ADR-2566. A skill review is a note of its branch

## Context

[ADR-0079](ADR-0079-the-skills-drift-check.md) records the hash of each source of a skill in `sources.toml`. Two branches that change one source write two hashes on one line. Nearly every pull request that changes the SDK then conflicts with the next one, and each conflict in the merge queue costs a rebuild. `.gitattributes` merge drivers do not help, because GitHub does not run them.

## Decision

Nothing that two branches both write is committed. This replaces the fingerprints of ADR-0079; its other checks stay.

The check compares the branch with its merge base on `origin/main`. When a source of a skill differs, the branch must also change `skills/<name>/`. `cargo xtask skills --accept <name>` does that for a skill that needs no edit: it writes `skills/<name>/reviews/<branch>`, with the changed sources and their hashes, and removes the notes that are already on main.

The `[fingerprint]` tables that exist are not read. They stay until the pull requests that were open at this change have merged, so that removing them conflicts with none.

## Consequences

- A note proves only that someone said they looked, as a fingerprint did.
- A source that changes again after the note does not fail the check.
- A check of main itself sees no difference. The check of each pull request is what holds.
