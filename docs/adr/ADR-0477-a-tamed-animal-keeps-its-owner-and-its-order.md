# ADR-0477. A tamed animal keeps its owner and its order

## Context

A tamed animal's owner and order to sit must survive a reload, also in a world that vanilla reads or wrote. An entity's `owner` in the kernel already means the plugin that spawned it.

## Decision

- The owner and the order are one value, `Tame`, on the kernel's entity and the saved entity, apart from what the mob's mind keeps.
- It is written as vanilla's `Owner` and `Sitting`, and read only where both are there.
- The mind hears whether it sits and where its owner is, never who that is.
- The kernel, not the mob, decides what a use of a tamed animal does. A use orders only with the main hand, because a client that predicts a pass sends the off hand too.

## Consequences

Horses save no `Sitting` and are not read as `Tame`.
