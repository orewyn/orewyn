# i0711. A block reads and edits a held item by name

Status: accepted

## Context

A cauldron asks what a held item's components say (a potion of water, a dye colour, banner patterns) and changes them. Components are opaque NBT to the kernel, and a vanilla provider may not depend on NBT or on storage.

## Decision

`BlockUse` carries `ItemFacts`, three flags that the container format reads. A provider answers `Held::Edited(ItemEdit)`, and the container format applies the edit. A block that needs another fact or change adds a variant to the two types.

## Consequences

The provider stays free of item data and the compiler checks every edit. Each new kind of question or change needs a variant, so a plugin cannot ask about components that have no name here.
