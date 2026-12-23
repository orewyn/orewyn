# 0640. The anti-cheat moves to its own repository

- Status: accepted
- Date: 2026-12-23

## Context

The owner asked to break the anti-cheat out of this repository as a product of its own, named assay.

## Decision

The plugin, its design documents, its decisions (0151, 0460, 0470, 0471), the recorded vanilla walks and the tests that play them live in [orewyn/assay](https://github.com/orewyn/assay). `cargo xtask movement-record` stays here, with the vanilla tooling, and takes the folder of the cases as `--dir`.

## Consequences

The check for a README in each installable plugin (0283) has no package left here and is removed. A change to the engine no longer runs the walk tests here. They run in assay when it moves its locked commit of this repository.
