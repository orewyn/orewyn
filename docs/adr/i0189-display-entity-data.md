# i0189. Plugins set entity data as checked named values

Status: accepted

## Context

The entities milestone asks for block, item and text display entities and interaction entities. A plugin already spawns and removes entities ([ADR i0194](i0194-plugin-entities.md)); what they show is synchronised entity data, a list of numbered, typed values that differs between versions. A wrong index or type makes a client disconnect, so a plugin must not write the list itself.

## Decision

- `host:entities/write` gets one function, `describe`: a binary NBT compound of named values. The keys follow vanilla's names. The host checks each one against the type of the entity and turns it into its index and type. Values that are not named keep what the entity has.
- One compound, not one function for each value: a plugin sets several in one call, and a later entity family adds keys without a contract change. Text is the text wire form and an item the packed item of `host:inventory`, so no second parser of either exists.
- Displays and interaction entities have all their values; `glowing` applies to every type. Other types have no other keys yet.
- The SDK builds the compound with `orewyn::entities::EntityData`.
- The indices are those of 26.4.1, read from the field order of the classes in the server jar.

## Consequences

The security questions ([standards](../design/security.md)): the new input is one host import, behind the existing permission `host:entities/write`. A call is at most 16,384 bytes and a text at most 512 styled runs, so a plugin with 1024 entities keeps a bounded amount. Numbers are finite, ranges and block state IDs are checked, items are checked as for inventories, and every key is checked against the type, again when the change applies, since another region may have reused the number. The edge sends no colour that a client cannot read and no empty list of text runs, for every text. There is no new listener, queue, file reader or config key.

A plugin cannot read the values back, and clicks on an interaction entity come with the interaction events (issue 203). The values are not saved, as the entity is not.
