# ADR-0412. A block reads and edits a held item by name

## Context

A cauldron asks what a held item's components say and changes them. Components are opaque NBT to the kernel, and a vanilla provider may not depend on NBT or storage.

## Decision

`BlockUse` carries `ItemFacts`, flags that the container format reads. A provider answers `Held::Edited(ItemEdit)`, and the container format applies the edit. A block that needs another fact or change adds a variant to the two types.

## Consequences

- Only components that have a name here can be asked about or changed.
