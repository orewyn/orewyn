# i1400. Every source of an item is named, and what is inside an item counts

Status: accepted

## Context

A duplication check ([orewyn/assay#21](https://github.com/orewyn/assay/issues/21)) needs to know that a gain with no source is one that no rule makes. Under [i1197](i1197-item-flow-is-a-count-of-the-owners.md) the crafter, the dispenser and an item taken out of a shulker box all looked like that.

## Decision

- The count includes the items inside `container`, `bundle_contents` and `charged_projectiles`, four deep. They belong to whoever holds the outer item, and are no part of its `components` hash. Intangible projectiles are not counted.
- A place that makes an item out of something else says how many of which item it made (`made_flow`). That names as many unexplained gains, wherever they land, and leaves moves alone. A name for an owner, as `note` gives, would stop a move in the same tick from being paired.
- Two rules name gains without a call: what stays of a used item (`remainder`) is `Crafted`, wherever it lands, and so is an item that only changed its components where it is.

## Consequences

- A new way to make an item calls `made_flow`, or its gains are `Other`. No type enforces this; the test `what_a_machine_makes_has_a_source_and_what_is_inside_an_item_is_counted` covers the known machines, not every one.
- The budget is by item, not by place: a dupe of an item in the very tick in which the game makes the same item is hidden up to that number.
- An owner that uses up an item in the tick in which a duplicate of it, with other components, appears on them hides that one.
- Decoding the contents costs a parse of each stack with changed components in each count. It runs only while a plugin listens.
- Security: no new packet, host import, file, listener, queue or config key. The depth and the component size limit bound the parse.
