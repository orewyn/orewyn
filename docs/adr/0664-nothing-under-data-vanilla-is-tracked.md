# 0664. Track nothing under data/vanilla

Status: accepted (changes the file layout of [0003](0003-licence.md) and [0012](0012-vanilla-data-not-committed.md))

## Context

`data/vanilla/` was in git only for its `NOTICE` and `README.md`. `cargo xtask extract-data` creates the folder itself.

## Decision

- Git tracks nothing under `data/vanilla/`; `.gitignore` excludes the whole folder.
- `extract-data` writes `data/vanilla/NOTICE`, so the data on disk still says whose it is. `LICENSE` states the exclusion itself.
- What the folder holds is described in [the vanilla data guide](../guides/vanilla-data.md).

## Consequences

A fresh checkout has no `data/vanilla/` until the data is extracted. Everything that reads it already fails with the command to run.
