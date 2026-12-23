# 0021. Play wire shapes beyond plain fields

Status: accepted

## Context

Step 7 puts every play packet of 26.4.1 into the schema. Most codecs map to the existing grammar, but a few vanilla codecs write shapes that fields in order cannot describe:

- Entity data: key byte, value, repeated until the byte 255.
- Equipment: slot byte with the 0x80 bit set while more slots follow.
- Player info update: one mask byte shared by every entry, then a count, then each entry's parts chosen by the mask.
- Entity motion and interaction points: `LpVec3`, a packed 48-bit vector with an optional VarInt.
- Minecart moves: `MoveDelta`, a VarInt that holds the on-ground bit and a step count.
- Advancement display: presence bits in an `i32`, not a byte.

A codec written by hand is not allowed (ADR 0004), so each shape needs a grammar form or a primitive type.

## Decision

- Grammar forms: `terminated(T, END)`, `chained(T)`, `masked_array(T[, N])` and `flags(REPR)`. Each maps to a generic type in `orewyn-protocol` (`Terminated`, `Chained`, `MaskedVec`) or to the existing flag fields (ADR 0019) with a wider integer.
- Primitive types: `lp_vec3` and `move_delta`, hand-written in `orewyn-protocol/src/types/`, as VarInt and NBT are. `LpVec3` keeps the wire bits, so decoding and encoding give the same bytes. Its `from_xyz` quantizes with the same operations in the same order as vanilla, and a test compares it with bytes from vanilla's `LpVec3.write`.
- `MaskedVec` checks when it is built that every item has the shared mask. A struct whose first field is `flags` gets a generated `Masked` impl.
- Play packets live in `schema/java/play/*.toml`, one file per topic. The `incomplete` flag is gone: a packet in the report that the schema does not list fails codegen, and an unknown packet is a decode error again in the edge and the test client.

## Consequences

- Every packet of every state is generated and round-trips in property tests.
- Generated enums reject IDs they do not list, where some vanilla enums wrap or clamp out-of-range IDs (`Direction`, `Rotation`, `Difficulty`). A modified client could send such an ID; orewyn disconnects it instead of guessing.
- `MaskedVec` keeps the raw mask, and `Chained` needs at least one item, as vanilla writes it. A stepped `MoveDelta` with no steps is written as a linear zero move, as vanilla does, so it decodes as linear.
- A vanilla boolean reads any non-zero byte as true; orewyn's `bool` accepts only 0 and 1, so a value always re-encodes to the same bytes.
