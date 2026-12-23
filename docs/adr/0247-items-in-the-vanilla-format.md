# 0247. Items are kept in the vanilla format

Status: accepted

## Context

Worlds move between vanilla and orewyn, so chests and players must read in both ([ADR 0201](0201-player-data-in-the-vanilla-format.md)).

## Decision

- A player file holds `Inventory`, `equipment`, `EnderItems` and `SelectedItemSlot`.
- A container block entity holds `Items` with `Slot`, and a furnace also `lit_time_remaining`, `lit_total_time`, `cooking_time_spent` and `cooking_total_time`. Other keys are kept.
- The kernel reads and writes block entities through the `ContainerFormat` trait, which `orewyn-anvil` implements, and writes a container at once on every change, so the chunk save keeps it. A burning furnace writes its timers every second.

## Consequences

A stop loses at most a second of a furnace's progress. An item that the data does not have is dropped with a warning. No file was opened in vanilla yet to verify the round trip.
