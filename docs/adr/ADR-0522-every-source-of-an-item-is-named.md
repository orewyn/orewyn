# ADR-0522. Every source of an item is named, and what is inside an item counts

## Context

A duplication check needs to know that a gain with no source in the item flow ([ADR-0487](ADR-0487-item-flow-is-a-count-of-the-owners.md)) is one that no rule makes.

## Decision

- The count includes the items inside `container`, `bundle_contents` and `charged_projectiles`, four deep. They belong to whoever holds the outer item and are no part of its `components` hash. Intangible projectiles are not counted.
- A place that makes an item out of something else says how many of which item it made (`made_flow`). That names as many unexplained gains, wherever they land, and leaves moves alone.
- Two rules name gains without a call: what stays of a used item (`remainder`) is `Crafted`, wherever it lands, and so is an item that only changed its components where it is.

## Consequences

- A new way to make an item calls `made_flow`, or its gains are `Other`. No type enforces this.
- The budget is by item, not by place: a dupe of an item in the tick in which the game makes the same item is hidden up to that number.
- An owner that uses up an item in the tick in which a duplicate with other components appears on them hides that one.
- Each count parses every stack with changed components, only while a plugin listens.
