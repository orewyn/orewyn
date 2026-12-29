# ADR-2780. Packages compile on a pool of their own

## Context

Wasmtime compiled the functions of a package on one thread, so a large package such as Fallow was most of a first start. A reload compiles while players are online, where a compile that takes every core would make ticks late.

## Decision

- Use the `parallel-compilation` feature of Wasmtime.
- A compile runs on a pool of its own, `orewyn-compile-*`, made for that compile. It has one thread for each core at a start, and half of the cores (at least one) at a reload.

## Consequences

A reload of a large package takes longer than a start of it on the same machine. The threads of a reload compile at normal priority: the cores that they leave free protect the tick. On a machine with one or two cores a reload compiles on one thread, as before.
