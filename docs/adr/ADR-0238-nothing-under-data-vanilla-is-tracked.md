# ADR-0238. Track nothing under data/vanilla

## Context

`cargo xtask extract-data` creates the folder itself.

## Decision

- Git tracks nothing under `data/vanilla/`; `.gitignore` excludes the whole folder.
- `extract-data` writes `data/vanilla/NOTICE`, so the data on disk says whose it is.

## Consequences

A fresh checkout has no `data/vanilla/` until the data is extracted. Everything that reads it fails with the command to run.
