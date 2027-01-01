# ADR-3621. A scheduled check asks whether the issues of the vanilla audit are open

## Context

The vanilla audit ([ADR-2732](ADR-2732-the-audit-says-what-a-block-lacks.md)) names the issue that has what is missing, and issues of Orewyn and Fallow close without a change to its tables.

## Decision

`cargo xtask audit-issues` fails when a row, in its state or its note, names an issue of Orewyn or Fallow that is not open. The workflow `audit.yml` runs it once a day. It is not part of `cargo xtask check`.

## Consequences

A pull request that closes an issue of the audit stays green, and the audit is wrong until someone reads the failed run. A change that finishes a row still updates it in the same pull request.
