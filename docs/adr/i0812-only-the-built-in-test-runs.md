# i0812. Only the built-in game test runs

Status: superseded by i0895

## Context

A test instance block runs a test instance of the registry. Vanilla ships one, `minecraft:always_pass`, a function test in an empty structure. Every other one comes from a data pack, which the instance does not load.

## Decision

The kernel knows `always_pass` by itself: its function, its structure of one air block and its setup tick. It has no structure loader and no block based runner.

## Consequences

The screens and the run behave as vanilla's on an instance without data packs. A test block gives no redstone signal, since nothing starts it. Tests from data packs, the block based runner and saving a structure come with [#895](https://github.com/orewyn/orewyn/issues/895).
