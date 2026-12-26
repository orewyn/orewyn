# ADR-0019. Extend the schema grammar for the other wire shapes

## Context

A few vanilla codecs (entity data, equipment, player info update, packed vectors, minecart moves, advancement display) write shapes that fields in order cannot describe, and no codec is written by hand.

## Decision

- Grammar forms: `terminated(T, END)`, `chained(T)`, `masked_array(T[, N])` and `flags(REPR)`. They map to the generic types `Terminated`, `Chained` and `MaskedVec`, or to flag fields ([ADR-0018](ADR-0018-flag-fields-in-the-schema.md)) with a wider integer.
- Primitive types `lp_vec3` and `move_delta` are hand-written, as VarInt and NBT are. `LpVec3` keeps the wire bits, so decoding and encoding give the same bytes, and `from_xyz` quantizes with the same operations in the same order as vanilla.
- `MaskedVec` checks when it is built that every item has the shared mask. A struct whose first field is `flags` gets a generated `Masked` impl.
- Play packets live in `schema/java/play/*.toml`, one file per topic. A packet in the report that the schema does not list fails codegen, and an unknown packet is a decode error in the edge and the test client.

## Consequences

- Generated enums reject IDs they do not list, where some vanilla enums wrap or clamp them (`Direction`, `Rotation`, `Difficulty`). A client that sends one is disconnected.
- `MaskedVec` keeps the raw mask, and `Chained` needs at least one item. A stepped `MoveDelta` with no steps is written as a linear zero move, as vanilla does.
- `bool` accepts only 0 and 1, where vanilla reads any non-zero byte as true, so a value always re-encodes to the same bytes.
