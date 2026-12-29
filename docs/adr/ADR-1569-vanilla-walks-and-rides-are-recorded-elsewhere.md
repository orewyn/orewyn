# ADR-1569. Walks and rides of the vanilla game are recorded in a private repository

## Context

[ADR-0214](ADR-0214-player-movement-in-vanilla-physics.md) has `cargo xtask movement-record` here. This public repository holds no Java source that it does not need to fetch the vanilla data ([#1848](https://github.com/orewyn/orewyn/pull/1848)), so the command was removed and no new walk could be recorded.

## Decision

- The recorder lives in the private repository orewyn/reeve, as `cargo xtask movement-record` there. It runs on what `cargo xtask extract-data` unpacked here.
- This repository gets the cases, their recordings and the tests that read them.

## Consequences

- A new walk or ride needs access to orewyn/reeve. The tests of the recorded ones run for everyone.
