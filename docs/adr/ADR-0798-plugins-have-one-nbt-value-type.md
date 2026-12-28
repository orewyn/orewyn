# ADR-0798. Plugins have one NBT value type, and it reads as vanilla reads

## Context

Three value types held NBT: one for the wire and the world formats, one for files that plugins read, and one for block entities and contracts. A plugin met the last two side by side, converted between them, and got different strings, depths and duplicate names from the same bytes.

## Decision

There are two types, both in `orewyn-nbt`.

- `Nbt` is what the instance reads from a client or a world. It keeps its memory budget, its explicit stack and its strict rules.
- `Tag`, with `Compound`, is what plugins and contracts use, for files as well. It replaces both small types.

`Tag` reads what vanilla reads and writes what vanilla reads:

| | Rule of `Tag` |
|---|---|
| Strings read | Modified UTF-8, also a zero byte, overlong forms, and the four-byte UTF-8 that orewyn wrote into files before. Anything else is an error, never a replacement character |
| Strings written | Modified UTF-8, cut between characters at 65535 bytes |
| Depth | 512 lists and compounds, and the root counts |
| Memory budget | None: a plugin reads inside its memory limit |
| Duplicate names | The last one wins |
| Compound | A map sorted by name, so that equal compounds give equal bytes |
| Trailing bytes | An error after a value without a name, which a contract carries. Ignored after the root of a file |
| Arrays | `ByteArray(Vec<i8>)`, `IntArray` and `LongArray`, as in `Nbt` |
| Empty list | Has no element type, and is written with the type 0 |
| Mixed list | Allowed. It is written as a list of compounds that hold the other values under an empty name, and read back without them |
| Errors | One type that says why |

- Reading, writing, cloning, comparing and dropping a `Tag` of the full depth each take at most half of the stack that a plugin has.
- The instance reads bytes that a plugin sent as `Tag` only behind a limit on their length.

## Consequences

- A file with a string that is not valid is refused, where a plugin got replacement characters before.
- The order of names in a file is lost, as it is in vanilla.
- A list of compounds that each hold one value under an empty name reads as a list of those values, as in vanilla.
- An unpaired surrogate is an error, although vanilla takes it, because a Rust string cannot hold it.
