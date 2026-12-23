# 0183. Player files keep advancements that are not loaded

Status: accepted

## Context

Vanilla writes `advancements/<uuid>.json` and `stats/<uuid>.json` through codecs, drops progress of advancements that no longer exist, and upgrades old files with its data fixers. An orewyn plugin that adds advancements can be disabled for a while.

## Decision

orewyn reads and writes the same formats (checked against the codecs of the 26.4.1 jar). Criteria an advancement no longer has are dropped and `done` is recomputed, as in vanilla. Entries of advancements the catalogue does not have are kept and written back unchanged. Unknown statistic types are dropped and returned to the caller to log. Files are written with `DataVersion` 5141 and older files are read without data fixers.

## Consequences

Disabling a plugin loses no progress. A vanilla server logs a warning for the extra entries and ignores them. A file from an older version may name things that were renamed, and those stay unmatched.
