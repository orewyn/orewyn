# ADR 0490: Rename the project to orewyn

Status: accepted (2026-12-23)

## Context

The project was called Loam. The owner chose a new name, orewyn, styled in lower case with no capitals.

## Decision

- The server crate and its binary are `orewyn` alone, not `orewyn-server`.
- Crates, binaries, the config file (`orewyn.toml`), WIT packages, plugin IDs, skills, metrics, environment variables and docs use the new name. There is no alias for the old one: the project has no release to stay compatible with.
- Prose writes "orewyn" in lower case, also at the start of a sentence and in headings. Identifiers follow their language: `OrewynExports`, `OREWYN_PACKAGE`.
- The magic numbers keep their length: the link handshake is `OREW`, a replay file starts with `OREWRPL1`, a capture file with `OREWCAP1`. Recordings made before the rename do not load.
- The GitHub repository moved from `ImTomEddy/loam` to `orewyn/orewyn`, and links point there.
- A check in `cargo xtask check` refuses the old name and a capitalised `orewyn`, so a branch written before the rename cannot bring either back.

## Consequences

A branch from before the rename needs the same renaming before it can merge: run the rename script on the branch, commit, then merge main.
