# ADR-0135. Player files keep advancements that are not loaded

## Context

Vanilla drops progress of advancements that no longer exist. A plugin that adds advancements can be disabled for a while.

## Decision

orewyn reads and writes vanilla's `advancements/<uuid>.json` and `stats/<uuid>.json`. Criteria that an advancement no longer has are dropped and `done` is recomputed, as in vanilla. Entries of advancements the catalogue does not have are kept and written back unchanged. Unknown statistic types are dropped and returned to the caller to log. Files are written with `DataVersion` 5141, and older files are read without data fixers.

## Consequences

Disabling a plugin loses no progress. A vanilla server logs a warning for the extra entries and ignores them. A file from an older version may name renamed things, which stay unmatched.
