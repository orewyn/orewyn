# ADR-0261. Plugins set entity data as checked named values

## Context

What a display entity shows is a list of numbered, typed values that differs between versions. A wrong index or type makes a client disconnect, so a plugin must not write the list itself.

## Decision

- `host:entities/write` has `describe`: a binary NBT compound of named values. The keys follow vanilla's names. The host checks each one against the type of the entity and turns it into its index and type. Values that are not named keep what the entity has.
- It is one compound, so a plugin sets several values in one call and a later entity family adds keys without a contract change. Text is the text wire form and an item the packed item of `host:inventory`.
- Displays and interaction entities have all their values; `glowing` applies to every type.
- The SDK builds the compound with `orewyn::entities::EntityData`.
- The indices are those of the field order of the classes in the server jar.
- The call needs the permission `host:entities/write`. It is at most 16,384 bytes and a text at most 512 styled runs. Numbers are finite, ranges and block state IDs are checked, items are checked as for inventories, and every key is checked against the type, again when the change applies. The edge sends no colour that a client cannot read and no empty list of text runs.

## Consequences

A plugin cannot read the values back.
