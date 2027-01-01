<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# Packet schema

`schema/java/` describes every packet of the Java Edition release that Orewyn targets. It is the single source of truth for packets ([ADR-0003](../docs/adr/ADR-0003-schema-is-source-of-truth.md)). `cargo xtask codegen` turns it into `crates/orewyn/src/protocol/generated/`, one Rust file per packet and per shared type.

## Why TOML

- **Readable**: a packet is a short table of named, typed fields.
- **Diff-friendly**: one field per line, no closing-bracket noise, stable key order.
- **No new dependency**: the config file already uses the `toml` crate.
- KDL was the alternative. It reads well for nested data, but needs another parser, and its Rust ecosystem is smaller. JSON has no comments. YAML has surprising implicit types.

## Files

| File | Contents |
|---|---|
| `version.toml` | The target release name, protocol version and `DataVersion` |
| `types.toml` | Shared types: enums, structs, tagged unions, registry IDs |
| `registries.toml` | The registries sent in the configuration state, in order |
| `typed-text.toml` | For each serverbound packet that can carry text, the events that check it or why it needs none ([ADR-3527](../docs/adr/ADR-3527-every-packet-with-text-names-its-check.md)) |
| `types/*.toml` | More shared types, one file per topic, read in name order after `types.toml` |
| `<state>.toml` | The packets of one state: handshake, status, login, configuration |
| `<state>/*.toml` | More packets of a state, one file per topic, read in name order after `<state>.toml`; play has only this directory |

Every state must list every packet of the packets report: `cargo xtask codegen` fails on a missing one.

Every entry has `versions = [from, to]`, an inclusive protocol version range. The generator keeps only entries whose range holds the target version.

## A packet

```toml
[[packet]]
name = "minecraft:intention"   # the vanilla name, as in the packets report
direction = "serverbound"      # or "clientbound"
id = 0x00
versions = [779, 779]
doc = "The first packet of every connection."
fields = [
  { name = "protocol_version", type = "varint" },
  { name = "host_name", type = "string(1024)" },
]
```

## Types

| Type | Wire form |
|---|---|
| `bool`, `i8`, `u8`, `i16`, `u16`, `i32`, `i64`, `f32`, `f64` | Big-endian |
| `varint`, `varlong` | Variable length, 7 bits per byte |
| `string(N)` | VarInt byte length, UTF-8, at most N UTF-16 units |
| `json(N)` | A `string(N)` that holds JSON |
| `identifier`, `uuid`, `position`, `angle` | As vanilla |
| `bitset`, `fixed_bitset(BITS)` | VarInt byte length, then the bytes, lowest bits first; or BITS/8 bytes |
| `nbt`, `nbt_compound`, `optional_nbt` | Network NBT (nameless root); `optional_nbt` may be an end tag |
| `text` | A text component as network NBT |
| `bytes(N)`, `rest(N)` | VarInt-prefixed bytes; the rest of the packet |
| `option(T)` | Boolean, then T if true |
| `array(T)`, `array(T, N)` | VarInt count, then T items (default limit 1,048,576) |
| `fixed(T, N)` | Exactly N items |
| `id_or(T)` | VarInt: 0 then inline T, or registry ID + 1 |
| `or(A, B)` | Boolean: true then A, false then B |
| `id_set` | VarInt: 0 then a tag name, or count + 1 then IDs |
| `patch(A, R)` | Count of A, count of R, the A items, the R items |
| `delimited(U)` | A union's tag, then its body with a VarInt byte length |
| `length_prefixed(T, N)` | T inside a VarInt byte length of at most N |
| `box(T)` | T on the heap, to break type cycles |
| `lp_vec3` | A low-precision vector: one zero byte, or 6 bytes of three 15-bit components and a scale, plus a VarInt of more scale bits when bit 2 is set |
| `move_delta` | A VarInt of the on-ground bit and a step count, then one `i16` delta, or a start flag and the steps (each a VarInt of ticks and a delta) |
| `terminated(T, END)` | Items, each a key byte below END then T, closed by the END byte (at most 256 items) |
| `chained(T)` | At least one item, each a key byte then T; the key's 0x80 bit says another item follows (at most 64 items) |
| `masked_array(T)`, `masked_array(T, N)` | One mask byte, a VarInt count, then the items' bodies; T is a struct whose first field is `flags`, and every item shares the mask |
| `flags`, `flags(REPR)` | One byte (or REPR: `u8`, `i8`, `i16`, `i32`, `i64`) of presence bits for the `flag` and `if_flag` fields after it; computed when encoding, so it has no Rust field |
| `flag(MASK)` | A boolean kept in bits of the last `flags` byte; nothing on the wire of its own |
| `if_flag(T, MASK)` | T, present when the bits of the last `flags` byte are set |
| `CamelName` | A shared type from `types.toml` |

Shared types live in `types.toml` and in the files of `types/`, which are read in name order as if they were one file:

- `[[enum]]`: named values with a `repr` (such as `varint`).
- `[[struct]]`: fields in order.
- `[[union]]`: a `tag` type, then the fields of the variant with that tag `id`. An optional `fallback` variant takes any other tag and keeps it in `tag_field`. The generated enum has `from_name`, which gives the variant with no fields that has a schema name, so the edge can map a vanilla name, such as a particle's, to a value.
- `[[registry_id]]`: a VarInt ID into one registry, as its own Rust type.

## Sources

Packet names and IDs come from the vanilla packets report (`cargo xtask extract-data`). Field layouts were read from the stream codecs of the 26.4.1 game, and cross-checked with the protocol pages on minecraft.wiki. When the report is present, `cargo xtask codegen` fails if a packet is missing or has a different ID.

The schema is Orewyn's own description of the wire format. It holds facts about the protocol (names, IDs, field order and types), not Mojang's code or data files ([ADR-0014](../docs/adr/ADR-0014-schema-is-original-work.md)).
