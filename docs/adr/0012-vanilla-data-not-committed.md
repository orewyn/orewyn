# 0012. Do not commit vanilla data

Status: accepted (changes the milestone 0.0.1 prompt, which had the data tool commit its output)

## Context

The milestone prompt had `cargo xtask extract-data` write Mojang's data into `data/vanilla/` and commit it. The owner decided that the repository holds no Mojang data at all.

## Decision

- `data/vanilla/` holds only its `NOTICE` and a `README.md` in git. `.gitignore` excludes everything else in it, including `data/vanilla/captures/`.
- `cargo xtask extract-data` downloads the official server jar from Mojang, checks its SHA-1, runs the data generator and writes `data/vanilla/<version>/`. It needs Java 25 or newer (the version Mojang's manifest names) and network access.
- The build needs no vanilla data. The instance reads `data/vanilla/<version>/` at start and refuses to start with a clear message that names the command to run, if the data is missing.
- Tests that need vanilla data fail with the same message when it is missing. CI runs `cargo xtask extract-data` first and caches the result by version.
- Captured vanilla traffic for the capture tests is recorded by `cargo xtask capture`, which runs the vanilla server locally. It is not committed either.

## Consequences

A fresh checkout needs one extra command before the instance runs or before the full test suite passes. The repository stays free of Mojang's work. CI depends on Mojang's download servers being reachable; the cache hides short outages.
