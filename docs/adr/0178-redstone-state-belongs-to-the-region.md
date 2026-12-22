# 0178. Redstone state belongs to the region

Status: accepted

## Context

Torch burnout counts the recent toggles of the whole world in vanilla, and a comparator stores
its output in a block entity. Regions merge and split.

## Decision

The engine stores nothing. The host keeps a `TorchToggles` for each region and the comparator
outputs with the blocks. A region merge calls `TorchToggles::merge`. The history is not saved, as
in vanilla.

## Consequences

A replay gives the same circuit state. A torch counts only toggles of its own region, which is
the same as vanilla for one region. The plugin must still join the sections of a circuit into one
region in the prepare phase; the engine does not.
