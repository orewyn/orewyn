# Protocol types, limits and codegen

## Schema and codegen

`schema/java/` describes every packet ([format](../../schema/README.md)). The build generates the codecs from it ([ADR-2643](../adr/ADR-2643-generated-packet-codecs-are-built.md)). Hand-written code in `orewyn::wire` and `orewyn::protocol` covers only primitive types, NBT and text components.

## Decoding rules

- `decode` takes a byte slice and returns a `Result`. It never panics.
- Every length is checked against a limit before any allocation.
- A packet must use all of its bytes. Trailing bytes are an error.

## Limits

| What | Limit |
|---|---|
| Frame (compressed or not) | 2,097,151 bytes (3-byte VarInt) |
| Decompressed packet | 8,388,608 bytes |
| String | the maximum the schema gives, in UTF-16 units as vanilla counts them, and at most 3 bytes per unit |
| Prefixed array | the maximum the schema gives, else 1,048,576 elements and never more than the remaining bytes |
| NBT depth | 512 |
| NBT total size | 2,097,152 bytes, bounded by the frame |
