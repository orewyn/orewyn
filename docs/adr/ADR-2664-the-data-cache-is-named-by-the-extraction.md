# ADR-2664. The name of the data cache holds a hash of the extraction

## Context

Data of another extraction is refused ([ADR-0411](ADR-0411-stale-vanilla-data-is-refused.md)). CI kept that data in a cache whose name changed only when someone raised a number, so a change to the extraction failed every test that starts an instance.

## Decision

`data-key.sh` adds to the name of the cache the same hash that `extract-data` records, computed from the files that `extraction.rs` lists. `recordings.yml` runs when one of them changes on main.

## Consequences

- After a change to the extraction, the recordings are made again, which takes hours. Until then the tests that read a recording skip themselves.
- The number is still raised for a change to `test-data.sh` or to a recorder.
